"""Offline E1359 storage tests. All receipts are synthetic and all worker calls are mocked."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_outlook_space as storage
from after_outlook_space import d, prior, space, _save


class Storage(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.devices = ['left', 'right']
        self.binding = dict(launch='a'*64, devices=self.devices, campaign='b'*64)

    def test_require_exact_previous_inventory_including_both_retirement_receipts(self):
        preview, done = [self.root/f'summit-00.{key}.json' for key in ('preview', 'done')]
        for path in (preview, done):
            _save(path, dict(total_bytes=123, committed=path == done))
        complete = self.root/'complete.json'
        _save(complete, prior._record(self.root, self.binding, [preview, done], storage.MINIMUM))
        with patch.object(storage, 'HEADROOM', d.digest(complete)):
            self.assertEqual(set(storage._previous_record(self.root, self.binding)), {preview, done, complete})
            with self.assertRaisesRegex(RuntimeError, 'headroom'):
                storage._previous_record(self.root, dict(self.binding, devices=self.devices[::-1]))
            done.write_bytes(done.read_bytes()+b' ')
            with self.assertRaisesRegex(RuntimeError, 'headroom'):
                storage._previous_record(self.root, self.binding)
        with self.assertRaisesRegex(RuntimeError, 'Unreviewed'):
            storage._previous_record(self.root, self.binding)

    def test_verify_all_four_input_seeds_in_order(self):
        bases = [(p.TARGET.absolute(), p.LAUNCH) for p in storage.BASES]
        self.assertEqual([p.name for p, _ in bases], [space.OUTLOOK, space.SUMMIT, space.UNROLL, space.CADENCE])
        with self.assertRaisesRegex(RuntimeError, 'bases'):
            storage.check_bases(bases[::-1])
        with patch.object(prior, '_regular', side_effect=lambda p: p), \
                patch.object(d, 'digest', return_value='c'*64), \
                patch.object(d, 'execute', side_effect=['verified']*3+['']) as calls, \
                patch.object(storage, '_seeds', storage._bind(prior._seeds, check_bases=storage.check_bases)):
            with self.assertRaisesRegex(RuntimeError, 'shared staging base'):
                storage._seeds(None, bases, Mock())
        self.assertEqual(calls.call_count, 4)

    def test_never_repeat_the_existing_summit_or_unroll_transactions(self):
        history = [(self.root/name/'attempt', 'a'*64, 'b'*64) for name in
                   (space.SUMMIT, space.UNROLL, *storage.OLDER)]
        free = storage.MINIMUM-1

        retired = []

        def simulate(batches):
            def recover(ssh, attempt, *args):
                nonlocal free
                for group in batches(attempt.parent):
                    retired.append(group)
                    free += 1
                return []
            return recover

        with patch.object(prior, '_history', return_value=iter(history)), \
                patch.object(prior, '_space', side_effect=lambda _: free), \
                patch.object(d, 'archives', return_value={'scratch': Mock()}) as stores, \
                patch.object(prior, '_batches', return_value=['first', 'second']), \
                patch.object(storage, '_bounded_study', side_effect=simulate):
            storage._older(None, self.devices, 'secret', Mock(), self.root)
            self.assertEqual(retired, ['first'])
            stores.assert_called_once_with(space.CADENCE, 'secret')

    def test_stale_older_receipts_cannot_trigger_new_work(self):
        history = [(self.root/name/'attempt', 'a'*64, 'b'*64) for name in
                   (space.SUMMIT, space.UNROLL, space.CADENCE)]
        _save(self.root/'cadence-01.done.json', {})

        def simulate(batches):
            return lambda ssh, attempt, *args: list(batches(attempt.parent))

        with patch.object(prior, '_history', return_value=iter(history)), \
                patch.object(prior, '_space', return_value=storage.MINIMUM), \
                patch.object(d, 'archives', return_value={'scratch': Mock()}), \
                patch.object(prior, '_batches', return_value=['first', 'second']), \
                patch.object(storage, '_bounded_study', side_effect=simulate), \
                self.assertRaisesRegex(RuntimeError, 'unexpected older'):
            storage._older(None, self.devices, 'secret', Mock(), self.root)

    def test_verify_window_on_resume_even_when_older_reclaim_is_unnecessary(self):
        after = self.root/'outlook'
        after.mkdir()
        evidence = self.root/'reclaim'
        evidence.mkdir()
        (evidence/'older').mkdir()
        marker = evidence/'window.json'
        row = dict(launch=storage.source.LAUNCH, committed=False, seed=False, token='c'*64,
                   slots={k: dict(files=74, missing=0, bytes=74*31_000_000) for k in '01'},
                   total_bytes=148*31_000_000)

        def commit(ssh, folder, spec, store, devices, guard):
            self.assertEqual((folder, spec.launch, devices), (after, row['launch'], self.devices))
            guard()
            _save(folder/'retire-window.intent.json', row)
            _save(folder/'retire-window.done.json', dict(row, committed=True))
            return row['total_bytes']

        archive = SimpleNamespace(bucket=storage.BUCKET, run=space.OUTLOOK, lane='scratch')
        args = (None, after, self.devices, 'secret', Mock(), self.binding, evidence)
        with patch.object(storage.retire_rounds, 'handoff', side_effect=commit) as handoff, \
                patch.object(prior, '_space', return_value=storage.MINIMUM), \
                patch.object(d, 'archives', return_value={'scratch': archive}) as stores:
            pin, receipts = storage._recover(*args, None)
            self.assertEqual((pin, receipts), (d.digest(marker), []))
            self.assertEqual(storage._recover(*args, pin), (pin, []))
            handoff.assert_called_once()
            stores.assert_called_once_with(space.OUTLOOK, 'secret')
            with self.assertRaisesRegex(RuntimeError, 'incomplete Outlook'):
                storage._window_status(after, dict(self.binding, launch='a'), marker)
            done = after/'retire-window.done.json'
            done.write_bytes(done.read_bytes()+b' ')
            with self.assertRaisesRegex(RuntimeError, 'incomplete Outlook'):
                storage._window_status(after, self.binding, marker)

    def test_an_incomplete_window_cannot_be_treated_as_a_new_attempt(self):
        marker = self.root/'window.json'
        self.assertIsNone(storage._window_status(self.root, self.binding, marker))
        _save(self.root/'retire-window.intent.json', dict(committed=False))
        with self.assertRaisesRegex(RuntimeError, 'incomplete Outlook'):
            storage._window_status(self.root, self.binding, marker)


class Traverse(unittest.TestCase):
    """Exercise the actual decision and receipt sequence with an offline worker."""

    def setUp(self):
        import after_outlook
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(patch.object(storage, 'Path', side_effect=lambda *p: root.joinpath(*p)))
        self.after = after = root/'.neural'/space.OUTLOOK/storage.ATTEMPT
        self.folder = folder = root/'.neural'/space.TRAVERSE/('attempt-'+'f'*32)
        self.enterContext(patch.object(storage.source, 'TARGET', after.parent))
        self.enterContext(patch.object(storage.plan, 'TARGET', folder.parent))
        after.mkdir(parents=True)
        folder.mkdir(parents=True)
        self.report = dict(games=69120, replication=dict(passes=False))
        _save(after/'outlook.verified.json', self.report)
        (after/'load.jsonl').touch()
        for name in prior.summit.PACKAGE:
            (folder.parent/name).touch()
        _save(folder/'selection.json', {})
        _save(folder/'claimed.json', {})
        claim = d.digest(folder/'claimed.json')
        self.enterContext(patch.dict(space.shared_failed.PINS, {'claimed.json': claim}))
        self.lease = dict(id=space.shared_failed.INSTANCE, gpus=2, gpu='test')
        self.receipt = root/'lease.json'
        campaign = d.digest(folder/'selection.json')
        _save(self.receipt.with_suffix('.stream'), dict(lease=self.lease, host='test', campaign=campaign,
                                                      claimed=str(folder/'claimed.json'), sha256=claim))
        self.ssh = Mock()
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'test'
        self.devices = ['a', 'b']
        self.enterContext(patch.object(after_outlook.previous, 'report', return_value=self.report))
        self.enterContext(patch.object(storage, 'previous_cleanup', return_value=[]))
        self.enterContext(patch.object(storage, 'records', return_value=[]))
        self.enterContext(patch.object(storage.follow, 'staging_bases', return_value=[
            (p.TARGET.absolute(), p.LAUNCH) for p in storage.BASES]))
        self.enterContext(patch.object(storage.follow, '_unstaged'))
        self.enterContext(patch.object(storage.follow, 'pin_sequence', return_value=campaign))
        self.enterContext(patch.object(storage.owner, '_owner'))
        self.enterContext(patch.object(d.v, 'watching', return_value=True))
        self.enterContext(patch.object(d, 'devices', return_value=self.devices))
        self.enterContext(patch.object(d, 'execute', side_effect=AssertionError('Unexpected remote command')))
        self.seeds = self.enterContext(patch.object(storage, '_seeds'))
        self.free = self.enterContext(patch.object(prior, '_space', return_value=storage.MINIMUM))
        self.credentials = self.enterContext(patch.object(d, 'credentials', return_value=['fake']))
        self.recover = self.enterContext(patch.object(storage, '_recover', return_value=(None, [])))

    def prepare(self):
        storage.prepare(self.ssh, self.folder, storage.plan.LAUNCH, self.after, self.receipt, self.lease,
                        self.devices, None, Mock(), Mock())

    def test_positive_screen_stops_before_claimed_worker_access(self):
        self.report['replication']['passes'] = True
        import json
        (self.after/'outlook.verified.json').write_text(json.dumps(self.report))
        with self.assertRaisesRegex(ValueError, 'Replicate Outlook'):
            self.prepare()
        self.seeds.assert_not_called()
        self.credentials.assert_not_called()

    def test_sufficient_room_and_reattachment_do_not_trigger_retirement(self):
        self.prepare()
        self.assertEqual(self.seeds.call_count, 2)
        self.free.return_value = storage.MINIMUM-1
        with self.assertRaisesRegex(RuntimeError, 'reserve'):
            self.prepare()
        (self.folder/'staging.json').touch()
        self.prepare()
        self.credentials.assert_not_called()
        self.recover.assert_not_called()

    def test_recheck_actual_free_space_before_publishing_success(self):
        self.free.return_value = storage.MINIMUM-1
        with self.assertRaisesRegex(RuntimeError, 'Insufficient space'):
            self.prepare()
        self.recover.assert_called_once()
        (self.folder/'staging.json').touch()
        with self.assertRaises((RuntimeError, ValueError, FileNotFoundError)):
            self.prepare()
        self.recover.assert_called_once()


if __name__ == '__main__':
    unittest.main()
