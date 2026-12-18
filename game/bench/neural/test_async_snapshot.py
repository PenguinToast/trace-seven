from dataclasses import replace
import json
from pathlib import Path
import sys
import tempfile
from threading import Event
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import Item, UploadFailed, UploadQueue


def item(step=1, slot=0, **kwargs):
    job = f'rate-{slot}'
    return replace(Item('a' * 64, job, step, slot, f'snapshot-{job}-{step}.tar.gz',
                        10, 'b' * 64, False, {'stamp': {'count': step}}), **kwargs)


class UploadTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)

    def test_journal_before_dispatch_order_independence_and_restart(self):
        started, release = Event(), Event()
        calls = []

        def dispatch(s):
            rows = json.loads((self.path / 'uploads.json').read_bytes())['rows']
            record, = [r['record'] for r in rows if r['item']['name'] == s.name]
            self.assertIsNone(record)
            calls.append(s.key)
            if s.key == item().key:
                started.set()
                self.assertTrue(release.wait(5))
            return {'step': s.step, 'digest': s.digest}

        with UploadQueue(self.path, dispatch) as q:
            with self.assertRaises(RuntimeError):
                UploadQueue(self.path, dispatch)
            try:
                f = q.submit(item())
                self.assertTrue(started.wait(5))
                self.assertIs(q.submit(item()), f)
                self.assertFalse(f.cancel())
                end = item(2, terminal=True)
                second = q.submit(end)
                q.submit(item(slot=1)).result(5)
                self.assertEqual(q.pending_bytes, 20)
                self.assertFalse(second.done())
                with self.assertRaises(TimeoutError):
                    q.drain(0)
                with self.assertRaises(ValueError):
                    q.submit(item(3))
                with self.assertRaises(ValueError):
                    q.submit(replace(end, digest='c' * 64))
            finally:
                release.set()
            second.result(5)['step'] = -1
            self.assertEqual(q.drain()[end.key]['step'], 2)
        with UploadQueue(self.path, self.fail) as reopened:
            self.assertEqual(reopened.submit(end).result()['step'], 2)
            self.assertEqual(reopened.pending_bytes, 0)
        self.assertEqual(calls, [item().key, item(slot=1).key, end.key])

    def test_backpressure_counts_running_and_waiting_items(self):
        for cap in [dict(max_bytes=20), dict(max_jobs=2)]:
            with self.subTest(cap=cap):
                release = Event()
                with UploadQueue(self.path / next(iter(cap)), lambda s: {'ok': release.wait(5)}, **cap) as q:
                    try:
                        q.submit(item())
                        q.submit(item(2))
                        with self.assertRaises(TimeoutError):
                            q.submit(item(3), timeout=0)
                        self.assertEqual(q.items(), [item(), item(2)])
                    finally:
                        release.set()
                    q.submit(item(3), timeout=5)
                    self.assertTrue(all(v['ok'] for v in q.drain(5).values()))
                    self.assertEqual(q.pending_bytes, 0)

    def test_mutation_does_not_change_retries_or_returned_items(self):
        release = Event()
        seen = []

        def dispatch(s):
            self.assertTrue(release.wait(5))
            seen.append(s.metadata['stamp'].pop('count'))
            if len(seen) == 1:
                raise TimeoutError()
            return {'verified': True}

        with UploadQueue(self.path, dispatch, retries=1, retry_delay=0) as q:
            s = item()
            future = q.submit(s)
            s.metadata.clear()
            q.items()[0].metadata.clear()
            release.set()
            self.assertEqual(future.result(5), {'verified': True})
            self.assertEqual(q.items(), [item()])
        self.assertEqual(seen, [1, 1])

    def test_close_retries_to_limit_and_keeps_item_for_later_recovery(self):
        calls = []

        def dispatch(s):
            calls.append(s.step)
            raise RuntimeError('grant expired')

        with self.assertRaises(UploadFailed):
            with UploadQueue(self.path, dispatch, retries=2, retry_delay=0,
                             retryable=lambda err: isinstance(err, RuntimeError)) as q:
                f = q.submit(item())
        self.assertEqual(calls, [1, 1, 1])
        self.assertIsInstance(f.exception(), UploadFailed)
        with UploadQueue(self.path, lambda s: {'confirmed': s.digest}) as q:
            self.assertEqual(q.drain(5), {item().key: {'confirmed': item().digest}})
        with self.assertRaises(RuntimeError):
            q.submit(item(2))

    def test_worker_failure_blocks_only_its_job_and_restart_replays_pending(self):
        calls, release = [], Event()

        def dispatch(s):
            self.assertTrue(release.wait(5))
            calls.append(s)
            if not s.slot:
                raise ValueError('rejected digest')
            return {'ok': True}

        with self.assertRaises(UploadFailed):
            with UploadQueue(self.path, dispatch, retry_delay=0) as q:
                first = q.submit(item())
                blocked = q.submit(item(2))
                other = q.submit(item(slot=1))
                release.set()
                for future in first, blocked:
                    with self.assertRaises(UploadFailed):
                        future.result(5)
                self.assertTrue(other.result(5)['ok'])
                with self.assertRaises(UploadFailed):
                    q.check()
                with self.assertRaises(UploadFailed):
                    q.submit(item(2, slot=1))
        self.assertCountEqual(calls, [item(), item(slot=1)])
        calls.clear()
        with UploadQueue(self.path, lambda s: calls.append(s) or {'ok': True}) as q:
            self.assertEqual(len(q.drain(5)), 3)
        self.assertEqual(calls, [item(), item(2)])

    def test_local_append_failure_preserves_preceding_inflight_commit(self):
        release = Event()
        calls = []

        def dispatch(s):
            calls.append(s)
            return {'ok': release.wait(5)}

        with self.assertRaises(UploadFailed):
            with UploadQueue(self.path, dispatch) as q:
                future = q.submit(item())
                with patch('async_snapshot.os.replace', side_effect=OSError('disk full')):
                    with self.assertRaises(OSError):
                        q.submit(item(2))
                release.set()
                self.assertTrue(future.result(5)['ok'])
        with UploadQueue(self.path, self.fail) as q:
            self.assertEqual(q.drain(), {item().key: {'ok': True}})
        self.assertEqual(calls, [item()])

    def test_interrupted_receipt_requires_idempotent_reconciliation(self):
        published, calls = {}, []

        def dispatch(s):
            calls.append(s)
            return published.setdefault(s.key, {'etag': s.digest})

        from async_snapshot import _write

        def fail_receipt(path, rows):
            if rows[0]['record'] is not None:
                raise OSError('disk full')
            _write(path, rows)

        with patch('async_snapshot._write', fail_receipt):
            with self.assertRaises(UploadFailed):
                with UploadQueue(self.path, dispatch) as q:
                    q.submit(item())
        self.assertEqual(calls, [item()])
        with UploadQueue(self.path, dispatch) as q:
            self.assertEqual(q.drain(5), published)
        self.assertEqual(calls, [item(), item()])
        self.assertEqual(len(published), 1)

    def test_invalid_identity_corruption_and_non_json_receipts_fail_closed(self):
        for change in (dict(digest='Z' * 64), dict(plan=''), dict(name='../path'),
                       dict(name='D:/file'), dict(name='COM1.tar.gz'), dict(step=0),
                       dict(slot=True), dict(size=-1), dict(job='x/y'), dict(terminal=0)):
            with self.assertRaises(ValueError):
                item(**change)
        with self.assertRaises(UploadFailed):
            with UploadQueue(self.path, lambda s: {'bad': float('nan')}, max_bytes=10) as q:
                with self.assertRaises(ValueError):
                    q.submit(item(size=11))
                q.submit(item())
        path = self.path / 'uploads.json'
        data = json.loads(path.read_bytes())
        data['rows'][0]['item']['step'] += 1
        path.write_text(json.dumps(data))
        with self.assertRaises(ValueError):
            UploadQueue(self.path, self.fail)


if __name__ == '__main__':
    unittest.main()
