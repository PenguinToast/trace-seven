"""Boundary tests for transferring trusted plans and untrusted worker data."""
import errno
import json
import os
import shlex
import shutil
import subprocess
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue as q
import cloud_vast as v
import queue_pack


class QueueTests(unittest.TestCase):
    def setUp(self):
        home = Path.cwd()
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.addCleanup(os.chdir, home)
        os.chdir(temp.name)
        self.root = Path('.neural/example')
        self.root.mkdir(parents=True)
        Path('reports').mkdir()
        Path('reports/example.log').write_text('start\n')
        self.job = dict(name='example', args=['.neural/example-source/bench/neural/scale.py'],
                        outputs=['.neural/example'])

    def test_restore_nested_checkpoint_input_without_unrelated_archives(self):
        consumer = dict(name='panel', args=['.neural/example-source/bench/neural/panel.py',
                                             '.neural/example/control/model.pt'], outputs=['.neural/panel'])
        other = dict(name='other', outputs=['.neural/other'])
        restored = {j['name']: self.root / (j['name'] + '.tar.gz') for j in (self.job, other)}
        with patch.object(q, 'workspace'), patch.object(q, 'execute', return_value=''), \
                patch.object(q, 'stage', return_value=(None, [])) as send:
            q.deploy(None, None, '', 'worker', self.root, [self.job, other, consumer],
                     [(2, consumer, None, None)], [], restored, True, {})
        self.assertEqual(send.call_args.args[3], [(restored['example'], 'example.tar.gz')])

    def test_seeded_deploy_rejects_aliases_and_changed_job_bytes_before_unpacking(self):
        folder = '/tmp/trace7-' + 'a' * 24
        seed = q.InputSeed('/tmp/trace7-' + 'b' * 24, 'c' * 64, 'd' * 64)
        payload = [Path('inputs.tar.gz'), Path('jobs.json')]
        args = (None, None, '', folder, self.root, [self.job], [], payload, {}, False, {})
        with patch.object(q, 'workspace'), patch.object(q, 'execute') as execute, \
                patch.object(q, 'stage', return_value=(None, ['e' * 64 + '  jobs.json'])) as send:
            for directory in (folder, seed.directory + '/..'):
                with self.assertRaisesRegex(ValueError, 'shared input'):
                    q.deploy(*args, seed=seed._replace(directory=directory))
            send.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'plan changed'):
                q.deploy(*args, seed=seed)
            self.assertEqual(send.call_args.args[3], [(payload[1], 'jobs.json')])
            execute.assert_not_called()

    def test_packed_controls_preserve_pins_and_fail_before_unpack_on_corruption(self):
        payload = [self.root / name for name in ('inputs.tar.gz', 'jobs.json', 'queue_pack.py',
                                                  'lanes.json', 'gpu_load.py')]
        for path in payload:
            path.write_bytes(path.name.encode())
        seed = q.InputSeed('/tmp/trace7-' + 'a' * 24, q.digest(payload[0]), q.digest(payload[1]))
        dest = '/tmp/trace7-' + 'b' * 24
        budget = object()
        checks = ''.join(f'{q.digest(src)}  {src.name}\n' for src in payload)
        packed = []

        def upload(connection, ssh, directory, inputs, **kwargs):
            self.assertIs(kwargs['budget'], budget)
            self.assertEqual(directory, dest)
            (path, name), = inputs
            packed.append(path.read_bytes())
            self.assertEqual(path.name, name)
            self.assertLess(path.stat().st_size, 1024)
            return 'fresh', [f'{q.digest(path)}  {name}']

        with patch.object(q, 'workspace'), patch.object(q, 'execute', return_value='ok') as run, \
                patch.object(q, 'stage', upload):
            args = (None, None, '', dest, self.root, [], [], payload, {}, False, {})
            for _ in range(2):
                self.assertEqual(q.deploy(*args, seed=seed, budget=budget), 'fresh')
                self.assertEqual((self.root / 'uploaded.sha256').read_text(), checks)
            self.assertEqual(packed[0], packed[1])
            cmd = run.call_args.args[1]
            self.assertIn(f"echo '{checks.rstrip()}' | sha256sum -c --quiet -", cmd)
            run.reset_mock()
            with self.assertRaisesRegex(ValueError, 'plan changed'):
                q.deploy(*args, seed=seed._replace(jobs_sha256='c'*64), budget=budget)
            run.assert_not_called()

        if sys.platform.startswith('linux'):
            unpack, _ = cmd.split(f'! test -L {seed.directory} && ', 1)
            test = ['sh', '-ec', unpack + 'true']
            bundle = Path('_controls.tar.gz')
            bundle.write_bytes(packed[0] + b'extra')
            self.assertNotEqual(subprocess.run(test, capture_output=True).returncode, 0)
            self.assertFalse(Path('jobs.json').exists())
            bundle.write_bytes(packed[0])
            subprocess.run(test, check=True, capture_output=True)
            for path in payload[1:]:
                self.assertEqual(Path(path.name).read_bytes(), path.read_bytes())
            Path('jobs.json').write_bytes(b'occupied')
            self.assertNotEqual(subprocess.run(test, capture_output=True).returncode, 0)
            self.assertEqual(Path('jobs.json').read_bytes(), b'occupied')

    def test_packed_controls_reject_duplicate_and_unexpected_names_before_upload(self):
        job = self.root / 'jobs.json'
        job.write_bytes(b'test')
        with patch.object(q, 'stage') as send:
            for invalid in ('jobs.json', '../jobs.json', 'repaired-sim', 'a.py'):
                with self.assertRaisesRegex(ValueError, 'Invalid deployment'):
                    q.stage_controls(None, None, '', [(job, 'jobs.json'), (job, invalid)], None)
            send.assert_not_called()

    def test_controller_handoff_monitors_original_command_and_collects_result_once(self):
        ssh, files, archive = MagicMock(), MagicMock(), MagicMock()
        archive.publish.return_value = dict(step=1, sha256='digest')
        files.stat.return_value.st_size = 10

        def follow(connect, client, directory, base, callback, poll, progress):
            self.assertIs(client, ssh)
            self.assertEqual(base, 'reports/example')
            callback(client, files, 0)
            return client

        def receive(_, name, path, limit, **kwargs):
            path.write_bytes(Path(name).read_bytes())

        def pack(*_):
            return json.dumps(queue_pack.snapshot(self.job, True, 0))

        with patch.object(q, 'start') as start, patch.object(q, 'monitor', follow), \
                patch.object(q, 'execute', pack), patch.object(q, 'receive', receive):
            result = q.snapshot_job(None, ssh, '', 'worker', self.root, 0, self.job, archive, None, attached=True)
        start.assert_not_called()
        self.assertIs(result, ssh)
        archive.publish.assert_called_once_with(1, self.root/'example.tar.gz', True)

    def test_delta_reuses_only_verified_bytes_and_survives_a_publish_retry(self):
        folder = Path('operator/attempt')
        folder.mkdir(parents=True)
        last = folder / 'example.tar.gz'
        first = self.root / 'scratch-002048.pt'
        first.write_bytes(os.urandom(128 * 1024))
        first.with_suffix('.json').write_text(json.dumps(dict(sha256=q.digest(first))))
        queue_pack.snapshot(self.job, False, 0)
        Path('snapshot.tar.gz').replace(last)
        previous = q.digest(last)
        second = self.root / 'scratch-004096.pt'
        second.write_bytes(os.urandom(2048))
        second.with_suffix('.json').write_text(json.dumps(dict(sha256=q.digest(second))))
        archive, files = MagicMock(), MagicMock()
        files.stat.return_value.st_size = 0
        attempts = []

        def execute(_, command):
            if 'queue_pack.py' in command:
                return json.dumps(queue_pack.snapshot(self.job, True, 1))
            return subprocess.check_output([sys.executable, *shlex.split(command)[1:]], text=True)

        def receive(_, remote, path, *args, **kwargs):
            self.assertLess(Path(remote).stat().st_size, 8192)
            if path.exists():
                self.assertEqual(q.digest(path), q.digest(Path(remote)))
            else:
                shutil.copyfile(remote, path)

        def publish(step, path, complete):
            self.assertEqual((step, complete, q.contents(path, self.job)), (2, True, 2))
            self.assertEqual(q.digest(last), previous)
            attempts.append(q.digest(path))
            if len(attempts) == 1:
                raise TimeoutError()
            return dict(step=step, sha256=attempts[-1])

        def monitor(*args, **kwargs):
            with self.assertRaises(TimeoutError):
                args[4](None, files, 0)
            args[4](None, files, 0)

        archive.publish.side_effect = publish
        with (patch.dict(os.environ, TRACE7_SNAPSHOT_DELTA='1'),
              patch.object(q, 'monitor', monitor), patch.object(q, 'receive', receive),
              patch.object(q, 'execute', execute)):
            q.snapshot_job(None, None, '', 'remote', folder, 0, self.job, archive, dict(step=1), attached=True)
        self.assertEqual(attempts, [q.digest(last)] * 2)
        with tarfile.open(last) as tar:
            for f in (first, second):
                self.assertEqual(tar.extractfile(f.as_posix()).read(), f.read_bytes())

    def test_local_reconstruction_keeps_wire_and_retries_without_reconnecting(self):
        wire = self.root / 'wire'
        wire.write_bytes(b'unchanged')
        output = self.root / 'reconstructed.tar.gz'
        with patch.object(q.shutil, 'disk_usage') as usage, patch.object(q.time, 'sleep') as sleep, \
                patch('snapshot_delta.restore') as build:
            usage.return_value.free = 70 << 20
            sleep.side_effect = lambda _: setattr(usage.return_value, 'free', 300 << 20)
            build.side_effect = [OSError(errno.ENOSPC, 'disk filled while writing'), 'verified']
            result = q.rebuild_delta(wire, output, {}, self.job, dict(tar_size=60 << 20))
            self.assertEqual(result, 'verified')
            self.assertEqual((sleep.call_count, build.call_count), (2, 2))
            self.assertEqual(wire.read_bytes(), b'unchanged')
            self.assertFalse(q._rebuilding)
            sleep.side_effect = None
            usage.return_value.free = 0
            with self.assertRaisesRegex(RuntimeError, 'local space'):
                q.rebuild_delta(wire, output, {}, self.job, dict(tar_size=60 << 20))
            self.assertEqual(build.call_count, 2)
            self.assertFalse(q._rebuilding)

    def test_peer_reconstruction_waits_for_the_expanded_tar_to_close(self):
        from concurrent.futures import ThreadPoolExecutor
        from threading import Event
        started, checked, release = Event(), Event(), Event()
        jobs = []

        def build(path, output, lookup, job, stamp):
            jobs.append(path)
            if path == 'first':
                started.set()
                self.assertTrue(release.wait(5))
            return path

        def space(_):
            if started.is_set():
                checked.set()
            return MagicMock(free=250 << 20)

        with patch.object(q.shutil, 'disk_usage', side_effect=space), \
                patch('snapshot_delta.restore', side_effect=build), ThreadPoolExecutor(2) as pool:
            def launch(name):
                return pool.submit(q.rebuild_delta, name, self.root / name, {}, self.job, dict(tar_size=80 << 20))
            a = launch('first')
            try:
                self.assertTrue(started.wait(5))
                b = launch('second')
                self.assertTrue(checked.wait(5))
                with q._disk:
                    self.assertEqual(jobs, ['first'])
            finally:
                release.set()
            self.assertEqual([a.result(), b.result()], ['first', 'second'])
        self.assertFalse(q._rebuilding)

    def test_cold_credit_pair_reuses_only_identical_updates_within_the_snapshot(self):
        import snapshot_delta
        job = dict(self.job, args=['.neural/example-source/bench/neural/submission_bench.py',
                                   '--credit-order', 'overlap-first'])
        last = Path('operator/attempt/old.tar.gz')
        weights = os.urandom(128 * 1024)
        for i in ('0', '1'):
            folder = self.root / i
            folder.mkdir()
            (folder / '0000.pt').write_bytes(weights)
            (folder / '0001.pt').write_bytes(os.urandom(4096))
        stamp = queue_pack.snapshot(job, True, 0)
        original = Path('snapshot.tar.gz')
        before = original.stat().st_size

        def execute(_, command):
            return subprocess.check_output([sys.executable, *shlex.split(command)[1:]], text=True)

        with patch.object(q, 'execute', side_effect=execute) as remote:
            self.assertIsNone(q.prepare_delta(None, '', self.job, last, stamp))
            remote.assert_not_called()
            lookup, wire = q.prepare_delta(None, '', job, last, stamp)
        self.assertFalse(lookup)
        self.assertEqual((wire['reused'], wire['saved_bytes']), (1, len(weights)))
        self.assertLess(wire['size'], before * .6)
        restored = Path('restored.tar.gz')
        snapshot_delta.restore(original, restored, lookup, job, wire)
        with tarfile.open(restored) as archive:
            for model in self.root.glob('*/*.pt'):
                self.assertEqual(archive.extractfile(model.as_posix()).read(), model.read_bytes())

    def test_omit_uncommitted_scale_updates(self):
        q.review([self.job])
        path = self.root / 'scratch-002048.pt'
        path.write_bytes(b'complete')
        (self.root / 'scratch-004096.pt').write_bytes(b'incomplete')
        self.assertEqual(queue_pack.snapshot(self.job, False, 0), {'count': 0})
        path.with_suffix('.json').write_text(json.dumps(dict(sha256=q.digest(path))))
        stamp = queue_pack.snapshot(self.job, False, 0)
        file = Path('snapshot.tar.gz')
        self.assertEqual(stamp, dict(count=1, sha256=q.digest(file)))
        self.assertEqual(q.contents(file, self.job), 1)
        with tarfile.open(file) as tar:
            self.assertNotIn('.neural/example/scratch-004096.pt', tar.getnames())
        path.write_bytes(b'corrupt')
        with self.assertRaises(ValueError):
            queue_pack.snapshot(self.job, False, 0)

    def test_ssh_retry_continues_one_snapshot_without_repacking_or_publishing_a_prefix(self):
        files, archive = MagicMock(), MagicMock()
        files.stat.return_value.st_size = 0
        archive.publish.return_value = dict(step=1, sha256='published')

        def monitor(_, ssh, directory, base, callback, poll, progress):
            with self.assertRaises(EOFError):
                callback(ssh, files, 0)
            archive.publish.assert_not_called()
            self.assertEqual(progress(), (0, 17))
            callback(ssh, files, 0)
            self.assertEqual(progress(), (1, 0))

        def interrupted(_, name, path, limit, *, resume_from, budget):
            self.assertIsNone(budget)
            data = Path(name).read_bytes()
            if not path.exists():
                path.write_bytes(data[:17])
                raise EOFError()
            self.assertEqual(path.read_bytes(), data[:17])
            with path.open('ab') as out:
                out.write(data[17:])

        stamp = queue_pack.snapshot(self.job, True, 0)
        with patch.object(q, 'start'), patch.object(q, 'monitor', monitor), \
                patch.object(q, 'execute', return_value=json.dumps(stamp)) as pack, \
                patch.object(q, 'receive', interrupted):
            q.snapshot_job(None, None, '', 'worker', self.root, 0, self.job, archive, None)
        pack.assert_called_once()
        archive.publish.assert_called_once_with(1, self.root/'example.tar.gz', True)

    def test_only_marked_native_rounds(self):
        self.job['args'] = ['.neural/example-source/bench/neural/native_trial.py']
        run = self.root / 'control'
        run.mkdir()
        for item in ['0000.ready.json', '0000.pt', 'args.json', '0001.pt', '0001.partial']:
            (run / item).write_bytes(b'test')
        queue_pack.snapshot(self.job, False, 0)
        file = Path('snapshot.tar.gz')
        self.assertEqual(q.contents(file, self.job), 1)
        with tarfile.open(file) as tar:
            self.assertEqual(set(tar.getnames()), {'reports/example.log', '.neural/example/control/args.json',
                             '.neural/example/control/0000.ready.json', '.neural/example/control/0000.pt'})

    def test_catalogue_job_snapshots_on_failure_and_preserves_legacy_payloads(self):
        inputs = Path('inputs.tar.gz')
        inputs.write_bytes(b'fixture')
        script = '.neural/example-source/bench/neural/native_trial.py'
        def package(mode):
            self.job['args'] = [script, self.root.as_posix(), mode, 'scratch']
            Path('jobs.json').write_text(json.dumps(dict(
                version=1, jobs=[self.job], image=q.IMAGE, inputs=q.digest(inputs))))
            return [p.name for p in q.plan_inputs(Path('.'))[2]]
        old = ['inputs.tar.gz', 'jobs.json', 'queue_pack.py', 'queue_native.py']
        self.assertEqual(package('--reuse'), old)
        self.assertEqual(package('--catalogue'), [*old, 'queue_catalogue.py'])
        run = self.root / 'control'
        run.mkdir()
        (run / '0000.ready.json').write_text('{}')
        (run / '0000.pt').write_text('admitted')
        (run / '0001.pt').write_text('torn')
        files, archive = MagicMock(), MagicMock()
        files.stat.return_value.st_size = 0
        archive.publish.return_value = dict(step=1, sha256='test')
        with (patch.object(q, 'start') as start,
              patch.object(q, 'monitor', side_effect=lambda *a, **kw: a[4](None, files, 1)),
              patch.object(q, 'execute', side_effect=lambda *_: json.dumps(queue_pack.snapshot(self.job, False, 0))),
              patch.object(q, 'receive', side_effect=lambda _, src, dst, limit, **kw: shutil.copyfile(src, dst))):
            q.snapshot_job(None, None, '', 'remote', Path('.'), 0, self.job, archive, None)
        self.assertIn('queue_catalogue.py', start.call_args.args[2])
        archive.publish.assert_called_once_with(1, Path('example.tar.gz'), False)
        with tarfile.open('example.tar.gz') as saved:
            self.assertIn(str((run / '0000.pt').as_posix()), saved.getnames())
            self.assertNotIn(str((run / '0001.pt').as_posix()), saved.getnames())

    def test_tar_is_data_only(self):
        file = Path('bad.tar.gz')
        for path in ('../model.pt', '.neural/example/../x.json', '.neural/example/worker.py',
                     '.neural/example2/trick.json', 'C:/file.pt', '.neural/example/model.pt:stream',
                     '.neural/example/link.json'):
            with tarfile.open(file, 'w:gz') as tar:
                tar.add('reports/example.log')
                entry = tarfile.TarInfo(path)
                if path.endswith('link.json'):
                    entry.type, entry.linkname = tarfile.SYMTYPE, '../outside'
                tar.addfile(entry)
            with self.assertRaises(ValueError):
                q.contents(file, self.job)

    def repair(self, store, *, first=True, depends=False):
        script = '.neural/reuse-a-source/bench/neural/native_trial.py'
        jobs = [dict(name=lane, outputs=['.neural/' + lane],
                     args=[script, '.neural/' + lane, '--reuse', lane, '--exe', '.neural/progress-e97a'])
                for lane in ('scratch', 'imitation')]
        jobs.append(self.job)
        if depends:
            self.job['args'].append('.neural/scratch/control.pt')
        root = self.root.resolve()
        plan = root / 'jobs.json'
        if not plan.exists():
            plan.write_text(json.dumps(dict(jobs=jobs)))
        folder = root / ('first' if first else 'second')
        folder.mkdir()
        exe = root.parent / 'trace7-sim'
        if first:
            exe.write_bytes(b'\x7fELFbuild')
        keys = q.repair_pair(root, folder, jobs, 'a' * 64, store, exe if first else None)
        derived = json.loads((folder / 'jobs.json').read_bytes())
        self.assertEqual(derived['jobs'], jobs)
        self.assertEqual(derived['repair']['sha256'], q.digest(folder / 'repaired-sim'))
        self.assertEqual(jobs[-1], json.loads(plan.read_bytes())['jobs'][-1])
        for j in jobs[:-1]:
            self.assertEqual(j['args'][-1], '.neural/repaired-sim')
        return keys

    @patch.object(q, 'QueueArchive')
    def test_repair_binds_both_lanes_and_is_recovered_automatically(self, archive):
        archive.return_value.restore.return_value = None
        keys = self.repair(None)
        self.assertEqual(set(keys), {'scratch', 'imitation'})
        self.assertEqual(keys['scratch'], keys['imitation'])
        self.assertNotEqual(keys['scratch'], 'a' * 64)
        self.assertEqual(keys, self.repair(None, first=False))

    @patch.object(q, 'QueueArchive')
    def test_repair_forbids_mixed_simulator_checkpoints(self, archive):
        archive.return_value.restore.side_effect = [None, dict(step=1, complete=False)]
        with self.assertRaisesRegex(ValueError, 'after a Reuse checkpoint'):
            self.repair(None)
        self.assertFalse((self.root / 'reuse-repair.json').exists())

    @patch.object(q, 'QueueArchive')
    def test_repair_detects_replaced_binary_on_resume(self, archive):
        archive.return_value.restore.return_value = None
        self.repair(None)
        (self.root.parent / 'trace7-sim').write_bytes(b'\x7fELFnew')
        with self.assertRaisesRegex(ValueError, 'repair changed'):
            self.repair(None, first=False)

    def test_repair_rejects_dependents_in_original_scope(self):
        with self.assertRaisesRegex(ValueError, 'dependent job'):
            self.repair(None, depends=True)

    def test_daily_guard_counts_only_training_contracts(self):
        folder = self.root / 'attempt-x'
        folder.mkdir()
        lease = folder / 'lease.json'
        now = 100000
        for label in ('another-project', 'trace7-neural-job'):
            lease.write_text(json.dumps(dict(label=label, id=12, deadline=now, submitted=now-3600, rate=.5)))
            if label.startswith('trace7'):
                with self.assertRaises(RuntimeError):
                    v.day_reservation(self.root.parent, now, 1440, 1.15)
                self.assertAlmostEqual(v.day_reservation(self.root.parent, now, 60, .4), 4.4001)
            else:
                self.assertAlmostEqual(v.day_reservation(self.root.parent, now, 1440, 1.15), 29.85)
