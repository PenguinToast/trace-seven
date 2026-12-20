"""No remote access. Failed E721 evidence cannot create a training receipt."""
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shared_failed as failed
import shared_failed_space as space


LOG = (b'Traceback (most recent call last):\n  File "ppo_graph.py"\n    self.capture_begin()\n'
       b'RuntimeError: Inplace update to inference tensor outside InferenceMode is not allowed')
PIN = sha256(b'checkpoint').hexdigest()


def marker():
    return json.dumps(dict(identity=dict(initial=failed.PARENT, workload=failed.WORKLOAD),
                           log=[dict(iteration=0)], files={'.pt': PIN})).encode()


class FailureTest(unittest.TestCase):
    def test_ambiguous_exit_or_extra_checkpoint_does_not_return_worker(self):
        job = SimpleNamespace(name='shared-a', slot=0, directory=failed.d.directory_for(failed.PLAN, '0'))
        with patch.object(failed, 'state', return_value='running') as state, patch.object(failed.d, 'execute') as read:
            with self.assertRaisesRegex(RuntimeError, 'exit 1'):
                failed.stopped(None, job)
            read.assert_not_called()
            state.return_value = '1'
            read.return_value = failed.WEIGHT+'\n'+failed.MARKER
            failed.stopped(None, job)
            read.return_value += '\n.neural/shared-a/lane1/0000.pt'
            with self.assertRaisesRegex(RuntimeError, 'inventory'):
                failed.stopped(None, job)

    def test_reject_unpublished_cloud_data(self):
        archive = MagicMock()
        archive._records.return_value = []
        archive.client.list_objects_v2.return_value = dict(Contents=[dict(Key='data/partial')])
        with self.assertRaisesRegex(RuntimeError, 'pending'):
            failed.drained([SimpleNamespace(archive=archive)])

    def test_monitor_restart_preserves_first_verified_capture(self):
        def snapshot(ssh, directory, target, budget, *, finish):
            self.assertTrue(finish)
            (target/'load.jsonl').write_bytes(b'{"devices":["a","b"]}\n')
            (target/'load-summary.json').write_bytes(summary)

        with TemporaryDirectory() as root, patch.object(failed.d, 'sample_read', snapshot), \
                patch.object(failed.d, 'execute', return_value='1') as status:
            dest = Path(root).resolve()
            summary = b'{"samples":56}'
            with self.assertRaisesRegex(RuntimeError, 'did not stop'):
                failed.monitor(None, dest, dest, ['a', 'b'], None)
            self.assertFalse(list(dest.iterdir()))
            status.return_value = '0'
            for _ in range(2):
                failed.monitor(None, dest, dest, ['a', 'b'], None)
            summary = b'{"samples":57}'
            with self.assertRaisesRegex(RuntimeError, 'differs'):
                failed.monitor(None, dest, dest, ['a', 'b'], None)
            self.assertEqual((dest/'load-summary.json').read_bytes(), b'{"samples":56}')

    def test_wrong_source_or_replacement_must_not_overwrite_capture(self):
        with self.assertRaisesRegex(RuntimeError, 'marker'):
            failed.marker_pin(marker().replace(failed.WORKLOAD.encode(), b'x'))
        with self.assertRaisesRegex(RuntimeError, 'Unrecognized'):
            failed.failure(LOG.replace(b'capture_begin', b'bad'))
        with self.assertRaisesRegex(RuntimeError, 'Unrecognized'):
            failed.failure(LOG.replace(b'Inplace update', b'other error'))
        with TemporaryDirectory() as root, patch.object(failed, 'remote_hash', return_value=PIN):
            path = Path(root)/'saved.pt'
            path.write_bytes(b'previous attempt')
            with self.assertRaisesRegex(RuntimeError, 'Captured E721'):
                failed.capture(None, 'd', 'w', path, None, 1024, PIN)
            with self.assertRaisesRegex(RuntimeError, 'relative to its marker'):
                failed.capture(None, 'd', 'w', path, None, 1024, '0'*64)
            self.assertEqual(path.read_bytes(), b'previous attempt')

    def test_only_return_idle_after_checked_monitor_and_final_fence(self):
        with ExitStack() as stack:
            def mock(obj, attr, **kw):
                return stack.enter_context(patch.object(obj, attr, **kw))
            path = Path(stack.enter_context(TemporaryDirectory())).resolve()
            (path/'deployed.json').write_text('{"devices":["a","b"]}')
            token = dict(lease=dict(gpu='4090'), host='pin')
            mock(failed, 'PRIOR', new=path)
            mock(failed, 'EVIDENCE', new=path/'evidence')
            check = mock(failed, 'verify_claim', return_value=token)
            mock(failed, 'guard')
            mock(failed, 'QuotedBudget')
            mock(failed, 'drained')
            mock(failed, 'stopped')
            mock(failed.follow, 'acquire', return_value=(None, {failed.PLAN: None}, None, token))
            mock(failed.d.lease, 'check')
            unhold = mock(failed.d.lease, 'unhold_stream')
            mock(failed.d, 'devices', return_value=['a', 'b'])
            ssh = mock(failed.d.v, 'connect').return_value.__enter__.return_value
            ssh.get_transport().get_remote_server_key().fingerprint = 'pin'
            jobs = [[SimpleNamespace(name='shared-'+s, directory=s)] for s in 'ab']
            mock(failed, 'jobs_for', return_value=jobs)

            def content(name):
                if name == failed.MARKER:
                    return marker()
                if name == failed.WEIGHT:
                    return b'checkpoint'
                return LOG if name.endswith('.log') else b'1'

            def receive(sftp, name, dest, limit, **kwargs):
                dest.write_bytes(content(name))

            mock(failed.d, 'receive', side_effect=receive)
            mock(failed, 'remote_hash', side_effect=lambda ssh, wd, name: sha256(content(name)).hexdigest())
            stop = mock(failed, 'monitor', side_effect=RuntimeError('timed out'))
            cleanup = MagicMock()
            stack.enter_context(patch.dict(sys.modules, shared_failed_space=cleanup))
            with self.assertRaisesRegex(RuntimeError, 'timed out'):
                failed.run(path, None, None)
            unhold.assert_not_called()
            cleanup.reclaim.assert_not_called()
            stop.side_effect = None
            cleanup.reclaim.side_effect = RuntimeError('reclamation failed')
            with self.assertRaisesRegex(RuntimeError, 'reclamation failed'):
                failed.run(path, None, None)
            unhold.assert_not_called()
            cleanup.reclaim.side_effect = None
            check.side_effect = [token, dict(token, host='other')]
            with self.assertRaisesRegex(RuntimeError, 'campaign moved'):
                failed.run(path, None, None)
            unhold.assert_not_called()
            check.side_effect = None
            failed.run(path, None, None)
            unhold.assert_called_once_with(None, token, drained=True, return_idle=True)
            self.assertEqual((path/'evidence'/'0000.pt').read_bytes(), b'checkpoint')


class FailedInputCopies(unittest.TestCase):
    """Exercise the operator protocol against synthetic worker responses."""

    def setUp(self):
        self.dest = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.folder = self.dest/'attempt'
        self.folder.mkdir()
        self.enterContext(patch.object(space, 'FAILED', self.folder))
        self.records = []
        self.keep = {}
        for slot, job in enumerate(('shared-a', 'shared-b')):
            directory = failed.d.directory_for(failed.PLAN, str(slot))
            files = {f'reports/{job}.exit': b'1\n', f'reports/{job}.log': LOG}
            if slot == 0:
                files.update({failed.WEIGHT: b'checkpoint', failed.MARKER: marker()})
            self.keep[str(slot)] = {}
            for name, raw in files.items():
                (self.dest/Path(name).name).write_bytes(raw)
                digest = sha256(raw).hexdigest()
                self.records.append((directory, name, digest))
                self.keep[str(slot)][name] = digest
        self.guard = MagicMock()
        self.free = self.enterContext(patch.object(space.d, 'execute', return_value='11692142592'))
        self.inputs = self.enterContext(patch.object(space.retire_inputs, '_inputs', return_value=(
            [['shared-a'], ['shared-b']], {'bun': 'a'*64, 'scratch.pt': PIN}, 'b'*64)))
        self.worker = self.enterContext(patch.object(space.retire_inputs, '_execute'))
        self.preview = dict(total_bytes=483_803_234, token='c'*64, committed=False,
                            slots={s: dict(files=2, bytes=241_901_617, missing=0) for s in ('0', '1')})
        self.worker.side_effect = [self.preview, dict(self.preview, committed=True)]

    def reclaim(self):
        space.reclaim(None, self.folder, self.dest, self.records, self.guard)

    def test_only_slot_archives_and_bun_retired_with_all_evidence_protected(self):
        self.reclaim()
        self.inputs.assert_called_once_with(self.folder.parent, failed.PLAN)
        self.assertEqual(self.worker.call_count, 2)
        copies = {s: {'inputs.tar.gz': 'b'*64, 'bun': 'a'*64} for s in ('0', '1')}
        for call, token, stage in zip(self.worker.call_args_list, (None, self.preview['token']), ('preview', 'done')):
            expected = [failed.PLAN, [], copies, None, False, token, self.keep]
            self.assertEqual(call.args, (None, space.retire_inputs._command(expected), failed.PLAN, False, token))
            result = json.loads((self.dest/f'inputs.{stage}.json').read_bytes())
            self.assertEqual(result, dict(self.preview, committed=token is not None))

    def test_enough_space_skips_both_operations(self):
        self.free.return_value = '12000000000'
        self.reclaim()
        self.guard.assert_called_once()
        self.inputs.assert_not_called()
        self.worker.assert_not_called()

    def test_unexpected_survivor_or_exit_refused_before_preview(self):
        with self.assertRaisesRegex(RuntimeError, 'survivor'):
            space.protected(self.records + self.records[:1], self.dest)
        directory, name, _ = self.records[0]
        (self.dest/Path(name).name).write_bytes(b'0\n')
        self.records[0] = directory, name, sha256(b'0\n').hexdigest()
        with self.assertRaisesRegex(RuntimeError, 'exit'):
            self.reclaim()
        self.worker.assert_not_called()

    def test_changed_checkpoint_after_preview_refuses_commit(self):
        def preview(*args):
            (self.dest/'0000.pt').write_bytes(b'changed')
            return self.preview

        self.worker.side_effect = preview
        with self.assertRaisesRegex(RuntimeError, 'local failure evidence'):
            self.reclaim()
        self.worker.assert_called_once()
        self.assertTrue((self.dest/'inputs.preview.json').is_file())
        self.assertFalse((self.dest/'inputs.done.json').exists())

    def test_inventory_or_guard_change_refuses_commit(self):
        self.preview['slots']['1']['missing'] = 1
        with self.assertRaisesRegex(RuntimeError, 'inventory'):
            self.reclaim()
        self.assertFalse((self.dest/'inputs.preview.json').exists())
        self.preview['slots']['1']['missing'] = 0
        self.worker.side_effect = [self.preview]
        self.guard.side_effect = [None, None, RuntimeError('lost lease')]
        with self.assertRaisesRegex(RuntimeError, 'lost lease'):
            self.reclaim()
        self.assertEqual(self.worker.call_count, 2)
        self.assertFalse((self.dest/'inputs.done.json').exists())


if __name__ == '__main__':
    unittest.main()
