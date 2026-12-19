"""Sparse retirement uses only temporary synthetic snapshots and a fake store."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import shlex
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import async_snapshot
from checkpoint_archive import CheckpointArchive
import queue_pack
import retire_inputs
import retire_rounds as retire
import tail_results
import test_queue_archive
import test_window_archive
import window_archive
import window_results


class WindowRetirement(unittest.TestCase):
    def prepare(self, reader=window_results):
        fixture = test_window_archive.WindowTests()
        self.addCleanup(fixture.doCleanups)
        fixture.setUp()
        for i in range(80):
            fixture.commit(i)
        fixture.panels(40, 16)
        self.spec = reader.protocol()
        self.store = CheckpointArchive(test_queue_archive.ObjectStore(), 'archive', 'test', self.spec.root, 'scratch')
        key = self.spec.launch
        attempt = self.attempt = Path('.neural').resolve()/self.spec.root/('attempt-'+'a'*32)
        (attempt/'outbox').mkdir(parents=True)
        for folder in (attempt, attempt/'outbox'):
            (folder/'uploads.lock').touch()
        (attempt/'deployed.json').write_bytes(window_archive.encode(
            dict(attempt=attempt.name, key=key, devices=['a', 'b'])))
        (attempt/'load.jsonl').write_bytes(b'{}')
        self.groups, self.rows, devices = [], [], []
        log = ['dual plan '+self.spec.root+' '+key, 'attempt '+attempt.name]
        for slot, name in enumerate(self.spec.seeds):
            root = '.neural/'+name
            job = dict(name=name, args=[fixture.job['args'][0], root, *fixture.job['args'][2:]],
                       outputs=[root, root+'-controls'])
            if Path(root) != fixture.root:
                shutil.copytree(fixture.root, root)
                shutil.copytree(str(fixture.root)+'-controls', root+'-controls')
                Path('reports/'+name+'.log').write_bytes(b'log')
            self.groups.append([(slot, job)])
            path = attempt/(name+'.tar.gz')
            sha = window_archive.native_snapshot(job, True, 0, vars(queue_pack))['sha256']
            shutil.copyfile(fixture.target, path)
            files, hashes = retire.read_archive(path, job, sha, extended=True, curve=True)
            committed = window_results.terminal(path, job, files, hashes)
            window = dict(manifest=hashes['window.json'], omitted_commitments=committed,
                          measured={p: v for p, v in hashes.items() if p.endswith('.pt')})
            devices.append(dict(slot=slot, job=name, archive=sha, window=window))
            archive = retire.d.QueueArchive(self.store, name, key)
            record = archive.publish(1, path, True)
            item = dict(plan=key, slot=slot, job=name, step=1, terminal=True, size=path.stat().st_size,
                        name=async_cloud.filename(name, 1), digest=sha,
                        metadata=dict(count=80, md5='e'*32, attempt=attempt.name))
            self.rows.append(dict(item=item, record=record))
            log.append(f'{name} completed 1 80 {sha} 1.0')
        self.archive = archive
        self.path = path
        self.journal()
        (attempt/'campaign.log').write_text('\n'.join(log))
        self.enterContext(patch.object(retire.d, 'plan', return_value=(self.groups, key, [])))
        self.enterContext(patch.object(reader, 'report', return_value=dict(devices=devices)))
        self.command = self.enterContext(patch.object(retire_inputs, '_command', wraps=retire_inputs._command))
        self.dispatch = self.enterContext(patch.object(retire_inputs, '_execute'))

    def journal(self):
        async_snapshot._write(self.attempt/'outbox/uploads.json', self.rows)

    def preview(self):
        retire.retire(None, self.attempt, self.spec, self.store)

    def test_handoff_requires_specific_prior_plan_and_rechecks_owner_at_dispatch(self):
        from unittest.mock import Mock
        import stream_follow
        self.prepare()
        pin = self.attempt/'selection.json'
        pin.write_text(json.dumps(dict(plan=self.spec.launch)))
        select = stream_follow.retirement_plan
        self.assertIsNone(select(None, (), None))
        self.assertEqual(select(self.attempt, (), self.spec.launch), self.spec)
        for prior, then, launch in ((None, (), self.spec.launch), (self.attempt, [1], self.spec.launch),
                                    (self.attempt, (), 'e'*64)):
            with self.assertRaises(RuntimeError):
                select(prior, then, launch)
        slots = {str(i): dict(files=74, bytes=74*31_000_000, missing=0) for i in (0, 1)}
        preview = dict(launch=self.spec.launch, seed=False, committed=False, token='a'*64, slots=slots,
                       total_bytes=148*31_000_000)
        guard, ssh = Mock(), Mock()
        intent = self.attempt/'retire-window.intent.json'
        done = self.attempt/'retire-window.done.json'

        def reply(client, command, launch, seed, commit):
            if commit:
                self.assertEqual(commit, preview['token'])
            client.get_transport()
            self.assertEqual(intent.exists(), commit is not None)
            return dict(preview, committed=commit is not None)

        self.dispatch.side_effect = reply
        def run(devices):
            return retire.handoff(ssh, self.attempt, self.spec, self.store, devices, guard)

        with self.assertRaises(ValueError):
            run(['b', 'a'])
        self.dispatch.assert_not_called()
        slots['1']['missing'] = 1
        with self.assertRaises(ValueError):
            run(['a', 'b'])
        slots['1']['missing'] = 0
        guard.side_effect = [None, None, None, RuntimeError('lost lease')]
        with self.assertRaisesRegex(RuntimeError, 'lost lease'):
            run(['a', 'b'])
        self.assertFalse(intent.exists())
        guard.side_effect = None
        self.assertEqual(run(['a', 'b']), preview['total_bytes'])
        self.assertEqual(json.loads(intent.read_bytes()), preview)
        self.assertEqual(json.loads(done.read_bytes()), dict(preview, committed=True))
        with self.assertRaisesRegex(ValueError, 'previous retirement'):
            run(['a', 'b'])

    def test_only_unscored_intermediates_are_candidates(self):
        self.prepare()
        self.preview()
        self.dispatch.assert_called_once()
        # Inspect the actual bounded command without sending or executing it.
        _, lanes, targets, _, _, _, protected = self.command.call_args.args[0]
        for slot, (name,) in enumerate(lanes):
            prefix = '.neural/'+name+'/'
            expected = {prefix+f'lane{i}/{n:04d}.pt' for i in (0, 1)
                        for n in range(40) if n not in (15, 19, 39)}
            self.assertEqual(set(targets[str(slot)]), expected)
            saved = protected[str(slot)]
            self.assertEqual(len(saved), 87)
            self.assertIn(prefix+'scratch.pt', saved)
            for path, sha in (targets[str(slot)] | saved).items():
                self.assertEqual(sha, retire.d.digest(Path(path)))
            for lane in ('lane0', 'lane1'):
                for n in range(40):
                    self.assertIn(prefix+lane+f'/{n:04d}.ready.json', saved)
                    if n in (15, 19, 39):
                        self.assertIn(prefix+lane+f'/{n:04d}.pt', saved)

    def test_absent_receipt_changed_r2_body_or_local_bytes_refuse_dispatch(self):
        self.prepare()
        key = self.archive._key(1)
        objects = self.store.client.objects
        receipt = objects.pop(key)
        with self.assertRaisesRegex(ValueError, 'Missing terminal'):
            self.preview()
        objects[key] = window_archive.encode(dict(json.loads(receipt), complete=False))
        with self.assertRaisesRegex(ValueError, 'Expected matching'):
            self.preview()
        objects[key] = receipt
        self.store.client.corrupt = self.archive._payload(json.loads(receipt))
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.preview()
        self.store.client.corrupt = None
        self.path.write_bytes(bytes(self.path.stat().st_size))
        with self.assertRaisesRegex(ValueError, 'readback'):
            self.preview()
        self.dispatch.assert_not_called()

    def test_tail_requires_exact_journal_count_and_job_pin(self):
        self.prepare(tail_results)
        self.preview()
        self.dispatch.assert_called_once()
        self.dispatch.reset_mock()
        self.rows[1]['item']['metadata']['count'] = 79
        self.journal()
        with self.assertRaisesRegex(ValueError, 'readback'):
            self.preview()
        self.rows[1]['item']['metadata']['count'] = 80
        self.journal()
        self.groups[1][0][1]['args'][5] = 'different-parent'
        with self.assertRaisesRegex(ValueError, 'manifest'):
            self.preview()
        self.dispatch.assert_not_called()


@unittest.skipUnless(sys.platform == 'linux', 'Linux worker uses /proc, flock and openat')
class StrictWorker(unittest.TestCase):
    def test_one_bad_copy_or_protected_receipt_blocks_both_slots(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        key = '1'*64
        worker = retire_inputs._WORKER.replace("'/tmp/trace7-'", repr(str(root/'trace7-')))
        self.assertNotIn('/tmp/trace7-', worker)
        self.enterContext(patch.object(retire_inputs, '_WORKER', worker))
        lanes = [['window-a'], ['window-b']]
        targets, protected = {}, {}
        for slot in ('0', '1'):
            folder = root/Path(retire.d.directory_for(key, slot)).name
            name = lanes[int(slot)][0]
            (folder/'reports').mkdir(parents=True)
            (folder/'reports'/(name+'.exit')).write_bytes(b'0\n')
            target = '.neural/'+name+'/lane1/0000.pt'
            marker = target[:-3]+'.ready.json'
            (folder/target).parent.mkdir(parents=True)
            (folder/target).write_bytes(b'checkpoint')
            (folder/marker).write_bytes(b'receipt')
            targets[slot] = {target: retire.d.digest(folder/target)}
            protected[slot] = {marker: retire.d.digest(folder/marker)}

        def run(commit=None):
            command = retire_inputs._command([key, lanes, targets, None, False, commit, protected])
            code = shlex.split(command)[2]
            self.assertIn(str(root), code)
            output = StringIO()
            with redirect_stdout(output), patch('os.unlink') as unlink:
                try:
                    exec(code, {})
                except Exception:
                    unlink.assert_not_called()
                    raise
                self.assertEqual(unlink.call_count, 2 if commit else 0)
                for call in unlink.call_args_list:
                    self.assertEqual(call.args, ('0000.pt',))
            return json.loads(output.getvalue())

        preview = run()
        self.assertEqual(preview['total_bytes'], 2*len(b'checkpoint'))
        self.assertTrue(run(preview['token'])['committed'])
        for path in (folder/target, folder/marker):
            with self.subTest(path=path):
                original = path.read_bytes()
                path.write_bytes(b'changed')
                with self.assertRaisesRegex(RuntimeError, 'Unexpected digest'):
                    run(preview['token'])
                path.rename(path.with_suffix('.missing'))
                with self.assertRaisesRegex(RuntimeError, 'Missing'):
                    run()
                path.write_bytes(original)


if __name__ == '__main__':
    unittest.main()
