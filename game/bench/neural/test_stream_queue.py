"""Detached scheduling with real lane threads and journals, no SSH or storage service."""
from base64 import b64encode
from contextlib import nullcontext
from dataclasses import replace
from hashlib import sha256
from itertools import count
from pathlib import Path
import sys
import tempfile
import threading
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
from async_snapshot import Item, UploadFailed, UploadQueue
import stream_queue as stream


class StreamTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.journal = self.root / 'uploads'
        self.ids = ('GPU-left', 'GPU-right')
        self.connection = Mock(side_effect=lambda: nullcontext(object()))
        self.prepare = Mock(return_value=True)
        self.finish = Mock()
        self.guard = Mock()
        # Mock only the scheduler clock. Real threads use bounded events,
        # never wall-clock delays to decide which work finished first.
        self.enterContext(patch.object(stream, 'time', SimpleNamespace(
            monotonic=count(0, 300).__next__, time=count(1).__next__, sleep=Mock())))
        self.freeze = self.enterContext(patch.object(async_cloud, 'freeze', side_effect=self.item))
        self.dispatch = self.enterContext(patch.object(async_cloud, 'Dispatcher', return_value=self.publish))
        self.plans = [self.plan('a'), self.plan('b')]
        self.job = self.plans[0][0][0]

    def plan(self, label):
        folder = self.root / ('cloud-' + label) / ('attempt-' + label * 32)
        folder.mkdir(parents=True)
        jobs = []
        for slot in range(2):
            name = f'{label}-{slot}'
            spec = dict(name=name, args=['bench/neural/scale.py'], outputs=['.neural/result-' + name])
            scope = dict(job=name, plan_sha256=label*64, version=1, run=folder.parent.name)
            jobs.append([async_cloud.Job(label*64, slot, slot, spec, folder, SimpleNamespace(scope=scope))])
        return jobs

    def schedule(self, *, paired=False):
        return stream.Schedule(self.plans, self.ids, self.journal, self.connection, self.guard,
                               None, self.prepare, self.finish, poll=0, paired=paired)

    def test_reduced_snapshot_limit_reaches_real_uploader(self):
        def build(limit):
            return stream.Schedule(self.plans, self.ids, self.journal, self.connection, self.guard,
                                   None, self.prepare, self.finish, upload_bytes=limit)

        for value in (True, 0, -1, 6_000_000_001):
            with self.assertRaises(ValueError):
                build(value)
        with patch.object(stream, 'UploadQueue', side_effect=RuntimeError('halt')) as make:
            with self.assertRaisesRegex(RuntimeError, 'halt'):
                build(4_000_000_000).run()
            self.assertEqual(make.call_args.kwargs['max_bytes'], 4_000_000_000)

    def test_timed_pair_waits_for_both_freezes_but_neither_publication(self):
        uploading, next_plan = threading.Event(), threading.Event()
        launched = set()

        def publish(item):
            if item.job == 'a-0':
                uploading.set()
                self.assertTrue(next_plan.wait(5))
            return self.publish(item)

        def status(ssh, job):
            if job.name not in launched:
                return 'absent'
            if job.name == 'a-1':
                self.assertTrue(uploading.wait(5))
            return '0'

        def launch(ssh, job, uid):
            launched.add(job.name)
            if job.name.startswith('b-'):
                prior = {x.job for x in schedule.queue.items() if x.terminal}
                self.assertTrue({'a-0', 'a-1'} <= prior)
                next_plan.set()

        self.dispatch.return_value = publish
        schedule = self.schedule(paired=True)
        with patch.object(stream, 'state', status), patch.object(stream, 'launch', launch):
            self.assertEqual(len(schedule.run()), 4)
        self.assertEqual(launched, {'a-0', 'a-1', 'b-0', 'b-1'})

    def test_pair_failure_releases_peer_without_starting_next_plan(self):
        schedule = self.schedule(paired=True)
        with patch.object(stream, 'state', side_effect=lambda ssh, j: '3' if j.slot else '0'):
            with self.assertRaisesRegex(RuntimeError, 'a-1 exited 3'):
                schedule.run()
        self.prepare.assert_called_once_with(self.plans[0])

    def test_verified_timing_rejections_release_pair_without_success_receipts(self):
        for (job,), script in zip(self.plans[0], ('edge_scatter.py', 'partial_graph.py'), strict=True):
            job.spec.update(args=['.neural/time-a-source/bench/neural/' + script], outputs=[])
        launched = set()

        def reject(ssh, job, budget):
            payload = b'failure'
            (job.folder / (job.name + '.failed.log')).write_bytes(payload)
            return sha256(payload).hexdigest()

        def status(ssh, job):
            if job.name not in launched:
                return 'absent'
            return '1' if job.key == self.job.key else '0'

        def launch(ssh, job, uid):
            if job.key != self.job.key:
                for (prior,) in self.plans[0]:
                    self.assertEqual((prior.folder / (prior.name + '.failed.log')).read_bytes(), b'failure')
            launched.add(job.name)

        schedule = self.schedule(paired=True)
        with patch.object(stream, 'state', status), patch.object(stream, 'launch', launch), \
                patch.object(stream, 'collect_rejection', side_effect=reject) as collect:
            records = schedule.run()
        self.assertEqual(launched, {'a-0', 'a-1', 'b-0', 'b-1'})
        self.assertCountEqual([c.args[1].name for c in collect.call_args_list], ['a-0', 'a-1'])
        self.assertCountEqual([name for _, name, _ in records], ['b-0', 'b-1'])
        self.assertCountEqual([i.job for i in schedule.queue.items()], ['b-0', 'b-1'])
        self.assertFalse(list(self.job.folder.glob('*.tar.gz')))
        self.assertNotIn(' completed ', (self.job.folder / 'campaign.log').read_text())

    def test_rejected_replay_cannot_restart_or_turn_into_a_success(self):
        for (job,) in self.plans[0]:
            job.spec.update(args=['.neural/time-a-source/bench/neural/edge_scatter.py'], outputs=[])
            (job.folder / (job.name + '.failed.log')).write_bytes(b'prior')
        for value in ('0', 'absent'):
            with self.subTest(value=value), patch.object(stream, 'state', return_value=value), \
                    patch.object(stream, 'launch') as launch:
                with self.assertRaisesRegex(RuntimeError, 'Changed worker status'):
                    self.schedule(paired=True).run()
                launch.assert_not_called()
                self.freeze.assert_not_called()

    def test_exit_one_in_training_still_stops_the_pair(self):
        with patch.object(stream, 'state', side_effect=lambda ssh, j: '1' if j.slot else '0'), \
                patch.object(stream, 'collect_rejection') as collect:
            with self.assertRaisesRegex(RuntimeError, 'a-1 exited 1'):
                self.schedule(paired=True).run()
        collect.assert_not_called()
        self.prepare.assert_called_once_with(self.plans[0])

    def test_rejection_requires_matching_script_exact_final_error_and_log_digest(self):
        job = self.job
        job.spec.update(args=['.neural/time-a-source/bench/neural/edge_scatter.py'], outputs=[])
        job.archive._records = Mock(return_value=[])
        path = job.folder / (job.name + '.failed.log')
        raw = b'Traceback\nRuntimeError: Changed parameters, moments, metrics or FP32 probe\n'
        digest = sha256(raw).hexdigest()
        budget = Mock()

        def reply(log, claimed=None):
            return f'{claimed or sha256(log).hexdigest()}  reports/{job.name}.log\n{b64encode(log).decode()}'

        with patch.object(stream.d, 'execute') as execute:
            for bad in [reply(raw, '0' * 64), reply(raw + b'RuntimeError: unrelated\n'),
                        reply(b'RuntimeError: Graph changed PPO metrics, model, AdamW or FP32 probe\n')]:
                execute.return_value = bad
                with self.assertRaisesRegex(RuntimeError, 'Unrecognized or corrupted'):
                    stream.collect_rejection(None, job, budget)
                self.assertFalse(path.exists())
            execute.return_value = reply(raw)
            self.assertEqual(stream.collect_rejection(None, job, budget), digest)
            self.assertEqual(path.read_bytes(), raw)
            path.write_bytes(b'other attempt')
            with self.assertRaisesRegex(RuntimeError, 'Changed rejection'):
                stream.collect_rejection(None, job, budget)
            self.assertEqual(path.read_bytes(), b'other attempt')

    def test_standalone_rejection_requires_two_disposable_phase_lanes(self):
        for (job,) in self.plans[0]:
            job.spec.update(args=[stream.PHASE_TRIAL], outputs=[])
        self.assertFalse(self.schedule().probes)
        self.plans = self.plans[:1]
        self.assertEqual(self.schedule().probes, {self.job.key})
        self.job.spec['outputs'] = ['.neural/weights']
        self.assertFalse(self.schedule().probes)
        self.job.spec.update(args=['.neural/time-a-source/bench/neural/slots_worker.py'], outputs=[])
        self.assertFalse(self.schedule().probes)

    def test_standalone_interleave_rejection_cannot_skip_output_or_mix_scripts(self):
        self.plans = self.plans[:1]
        for (job,) in self.plans[0]:
            job.spec.update(args=[stream.INTERLEAVE_TRIAL], outputs=[])
        self.assertEqual(self.schedule().probes, {self.job.key})
        self.job.spec.update(outputs=['.neural/weights'])
        self.assertFalse(self.schedule().probes)
        self.job.spec.update(args=[stream.MENU_OVERLAP_TRIAL], outputs=[])
        self.assertFalse(self.schedule().probes)
        for (job,) in self.plans[0]:
            job.spec.update(args=[stream.MENU_OVERLAP_TRIAL], outputs=[])
        self.assertEqual(self.schedule().probes, {self.job.key})
        self.job.spec.update(args=[stream.BOARD_TRIAL], outputs=[])
        self.assertFalse(self.schedule().probes)
        for (job,) in self.plans[0]:
            job.spec.update(args=[stream.BOARD_TRIAL], outputs=[])
        self.assertEqual(self.schedule().probes, {self.job.key})
        self.job.spec.update(args=[stream.BAG_TRIAL], outputs=[])
        self.assertFalse(self.schedule().probes)
        for (job,) in self.plans[0]:
            job.spec.update(args=[stream.BAG_TRIAL], outputs=[])
        self.assertEqual(self.schedule().probes, {self.job.key})
        self.job.spec.update(args=[stream.PHASE_TRIAL], outputs=[])
        self.assertFalse(self.schedule().probes)

    def test_phase_benchmark_requires_an_explicit_cuda_allocator_limit(self):
        job = self.job
        job.spec.update(args=[stream.PHASE_TRIAL], outputs=[])
        job.archive._records = Mock(return_value=[])
        for cause in [b'ValueError: malformed workload', b'torch.OutOfMemoryError: CUDA out of memory.',
                      b'torch.OutOfMemoryError: CUDA out of memory. GPU 0, 10.38 GiB allowed; occupied']:
            raw = cause + b'\nRuntimeError: Trainer process failed\n'
            digest = sha256(raw).hexdigest()
            data = f'{digest}  reports/{job.name}.log\n{b64encode(raw).decode()}'
            with patch.object(stream.d, 'execute', return_value=data):
                if b'allowed' in cause:
                    self.assertEqual(stream.collect_rejection(None, job, Mock()), digest)
                else:
                    with self.assertRaisesRegex(RuntimeError, 'Unrecognized nested'):
                        stream.collect_rejection(None, job, Mock())

    def test_failed_readouts_cannot_relaunch_or_substitute_different_evidence(self):
        name = 'readout-593-a'
        spec = dict(name=name, args=[stream.READOUT_TRIAL, '--slot', '0'], outputs=[])
        job = async_cloud.Job(stream.READOUT_LAUNCH, 0, 0, spec, self.job.folder,
                              Mock(_records=Mock(return_value=[])))
        self.assertTrue(stream._readout_job(job))
        for changed in (replace(job, slot=1), replace(job, key='b'*64),
                        replace(job, spec=dict(spec, outputs=['.neural/weights']))):
            self.assertFalse(stream._readout_job(changed))
        raw = b'Different exception'
        remote = sha256(raw).hexdigest()+'  reports/'+name+'.log\n'+b64encode(raw).decode()
        with patch.object(stream.d, 'execute', return_value=remote), self.assertRaisesRegex(
                RuntimeError, 'Unrecognized readout rejection'):
            stream.collect_rejection(None, job, Mock())
        (job.folder/'campaign.log').write_text('worker exit '+name+' 1 10\n')
        runner = self.schedule()
        runner.queue = Mock(items=Mock(return_value=[]))
        with (patch.object(stream, 'state', return_value='absent'), patch.object(stream, 'launch') as launch,
              self.assertRaisesRegex(RuntimeError, 'Changed worker status')):
            runner.run_job(job, True)
        launch.assert_not_called()

    def join_plan(self):
        plan = []
        for slot, suffix in enumerate('ab'):
            spec = dict(name='join-491-' + suffix, outputs=[],
                        args=['.neural/bounded-ab-source/bench/neural/queue_join.py', '--slot', str(slot)])
            plan.append([async_cloud.Job('226e719044bd293124aaa195c5dedcdaf147b0d13a18772ee0bb47c2e1e7283b',
                                         slot, slot, spec, self.job.folder, Mock(_records=Mock(return_value=[])))])
        return plan

    @staticmethod
    def join_log(slot):
        return (b'Traceback (most recent call last):\n'
                b"    return _cuda_load_module(binary.asm['cubin'], [meta.name])[meta.name]\n"
                b'           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^\n'
                b'  File "torch/cuda/_utils.py", line 100, in _check_cuda\n'
                b'    raise RuntimeError(f"CUDA error: {error_message}")\n'
                b'RuntimeError: CUDA error: invalid device context\n'
                b'Traceback (most recent call last):\n'
                b'    subprocess.run([sys.executable, \'-IB\', *sys.argv, \'--preflight\'], check=True)\n'
                b"subprocess.CalledProcessError: Command '['/opt/conda/bin/python', '-IB', "
                b"'.neural/bounded-ab-source/bench/neural/queue_join.py', '--slot', "
                + f"'{slot}', '--preflight']' returned non-zero exit status 1.\n".encode())

    def test_join_rejection_uses_both_pinned_errors_and_excludes_measurements(self):
        import join_rejected as reader

        root = self.root.resolve()/'cloud-join-e491'
        attempt = root/'attempt-case'
        attempt.mkdir(parents=True)
        lines = ['dual plan '+root.name+' '+stream.JOIN_LAUNCH, 'attempt '+str(attempt)]
        for slot, name in enumerate(('join-491-a', 'join-491-b')):
            raw = self.join_log(slot)
            (attempt/(name+'.failed.log')).write_bytes(raw)
            lines.extend([f'device {slot} {name} 1', f'starting {name} restored markers 0 2',
                          f'rejected {name} {sha256(raw).hexdigest()} 3'])
        log = attempt/'campaign.log'
        log.write_text('\n'.join(lines))
        with patch.object(reader.plan, 'TARGET', root), patch.object(reader.plan, 'build', return_value={}):
            result = reader.report(attempt)
            self.assertFalse(result['accepted'])
            self.assertIsNone(result['comparisons'])
            self.assertEqual(len(result['failures']), 2)
            for changed in [lines[:-1], lines+['join-491-b completed 1 0 bad 4'], lines+['rejected join-491-a bad 4']]:
                log.write_text('\n'.join(changed))
                with self.assertRaises(ValueError):
                    reader.report(attempt)

    def test_join_failure_drains_only_exact_standalone_pair_without_archives(self):
        self.plans = [self.join_plan()]
        schedule = self.schedule()
        schedule.budget = Mock()
        expected = {}

        def reply(ssh, command):
            job, = [j for (j,) in self.plans[0] if f'reports/{j.name}.log' in command]
            raw = self.join_log(job.slot)
            digest = sha256(raw).hexdigest()
            expected[job.key, job.name] = digest
            return f'{digest}  reports/{job.name}.log\n{b64encode(raw).decode()}'

        with patch.object(stream, 'state', return_value='1'), patch.object(stream, 'launch') as launch, \
                patch.object(stream.d, 'execute', side_effect=reply):
            self.assertEqual(schedule.run(), {})
        self.assertEqual(len(expected), 2)
        self.assertEqual(schedule.rejected, expected)
        self.assertFalse(schedule.queue.items())
        self.freeze.assert_not_called()
        launch.assert_not_called()
        self.finish.assert_called_once_with(self.plans[0])
        for (job,) in self.plans[0]:
            self.assertEqual((job.folder / (job.name + '.failed.log')).read_bytes(), self.join_log(job.slot))

    def test_join_requires_pinned_plan_and_exact_jobs(self):
        pair = self.join_plan()
        self.plans = [pair, self.plans[1]]
        self.assertFalse(self.schedule().probes)
        self.plans = [pair]
        self.assertFalse(self.schedule(paired=True).probes)
        self.plans = [[[replace(j, key='f'*64)] for (j,) in pair]]
        self.assertFalse(self.schedule().probes)
        job = pair[0][0]
        for bad in (replace(job, index=1), replace(job, spec=dict(job.spec, name='other')),
                    replace(job, spec=dict(job.spec, args=[stream.JOIN_TRIAL, '--slot', '1'])),
                    replace(job, spec=dict(job.spec, outputs=['.neural/weights']))):
            self.plans = [[[bad], pair[1]]]
            self.assertFalse(self.schedule().probes)
            with self.assertRaises(RuntimeError):
                stream.collect_rejection(None, bad, Mock())
        job.archive._records.return_value = ['earlier upload']
        with self.assertRaisesRegex(RuntimeError, 'earlier uploads'):
            stream.collect_rejection(None, job, Mock())

    def test_join_rejects_other_preflight_failures_or_results(self):
        raw = self.join_log(0)
        stream.check_join_failure(0, b'compiler warning\n' + raw)
        stream.check_join_failure(0, b'\n'.join(line for line in raw.splitlines() if b'^' not in line))
        for bad in (self.join_log(1), raw.replace(b'--preflight', b'--cpu-smoke'),
                    raw.replace(b'invalid device context', b'out of memory'),
                    raw.replace(b'raise RuntimeError', b'raise OtherError'),
                    raw.replace(b'_cuda_load_module', b'_other'), raw.replace(b'status 1.', b'status 2.'),
                    b'ValueError: other\n' + raw, b'  {"arm":"stock"}\n' + raw, raw + b'other\n'):
            with self.subTest(bad=bad), self.assertRaisesRegex(RuntimeError, 'Unrecognized join'):
                stream.check_join_failure(0, bad)

    def test_slots_rejects_only_a_change_in_its_verified_signature(self):
        job = self.job
        job.spec.update(args=['.neural/time-a-source/bench/neural/slots_worker.py'], outputs=[])
        job.archive._records = Mock(return_value=[])
        for message in ['Unexpected graph replay or fallback', 'Changed behavior, histories or traffic']:
            raw = f'RuntimeError: {message}\n'.encode()
            digest = sha256(raw).hexdigest()
            data = f'{digest}  reports/{job.name}.log\n{b64encode(raw).decode()}'
            with patch.object(stream.d, 'execute', return_value=data):
                if message.startswith('Unexpected'):
                    with self.assertRaisesRegex(RuntimeError, 'Unrecognized or corrupted'):
                        stream.collect_rejection(None, job, Mock())
                else:
                    self.assertEqual(stream.collect_rejection(None, job, Mock()), digest)

    @staticmethod
    def item(ssh, job, step, previous, terminal):
        payload = f'{job.name}-{step}'.encode()
        return Item(job.key, job.name, step, job.slot, async_cloud.filename(job.name, step),
                    len(payload), sha256(payload).hexdigest(), terminal,
                    dict(count=previous + 1, attempt=job.folder.name, md5='1'*32))

    def publish(self, item):
        job = next(j for p in self.plans for lane in p for j in lane if (j.key, j.name) == item.key[:2])
        job.check(item)
        (job.folder / (job.name + '.tar.gz')).write_bytes(f'{job.name}-{item.step}'.encode())
        return dict(step=item.step, complete=item.terminal, sha256=item.digest)

    def test_queue_pressure_defers_optional_freeze_but_keeps_terminal(self):
        blocked, release = threading.Event(), threading.Event()

        def wait(item):
            blocked.set()
            self.assertTrue(release.wait(5))
            return self.publish(item)

        scheduler = self.schedule()
        with UploadQueue(self.journal, wait, max_jobs=2) as queue:
            scheduler.queue = queue
            self.assertTrue(queue.room_for_intermediate())
            queue.submit(self.item(None, self.plans[0][1][0], 1, 0, False))
            try:
                self.assertTrue(blocked.wait(5))
                self.assertFalse(queue.room_for_intermediate())
                with patch.object(stream, 'state', side_effect=['running', 'running', '0']):
                    scheduler.run_job(self.job, False)
                self.freeze.assert_called_once()
                self.assertTrue(self.freeze.call_args.args[-1])
            finally:
                release.set()
            self.assertEqual(len(queue.drain(timeout=5)), 2)
            self.assertTrue(queue.room_for_intermediate())

    def test_independent_next_plan_starts_while_prior_upload_and_other_lane_are_busy(self):
        uploading, started = threading.Event(), threading.Event()
        launches = {}

        def dispatch(item):
            if item.job == 'a-0':
                uploading.set()
                self.assertTrue(started.wait(5), 'Next plan waited for upload')
            return self.publish(item)

        def state(ssh, job):
            if job.name not in launches:
                return 'absent'
            if job.name == 'a-1':
                self.assertTrue(started.wait(5), 'Independent lanes waited for each other')
            return '0'

        def launch(ssh, job, uid):
            self.assertNotIn(job.name, launches)
            launches[job.name] = uid
            if job.name == 'b-0':
                self.assertTrue(uploading.wait(5))
                self.assertFalse((self.job.folder / 'a-0.tar.gz').exists())
                started.set()

        self.dispatch.return_value = dispatch
        with patch.object(stream, 'state', state), patch.object(stream, 'launch', launch):
            records = self.schedule().run()
        self.assertEqual(launches, {f'{k}-{i}': self.ids[i] for k in 'ab' for i in range(2)})
        self.assertEqual(len(records), 4)
        self.assertEqual(self.prepare.call_count, 2)
        self.assertEqual(self.finish.call_count, 2)
        self.assertCountEqual([c.args[0] for c in self.finish.call_args_list], self.plans)

        # Journaled terminal receipts survive controller restarts. Reopening
        # must neither launch nor upload again, and local bytes must still match.
        self.dispatch.return_value = Mock(side_effect=AssertionError('Unexpected second publication'))
        self.prepare.return_value = False
        self.connection.reset_mock()
        self.assertEqual(self.schedule().run(), records)
        for plan in self.plans:
            content = (plan[0][0].folder / 'campaign.log').read_text()
            for group in plan:
                self.assertEqual(content.count(f'{group[0].name} completed 1 '), 1)
        (self.job.folder / 'a-0.tar.gz').write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'terminal archive'):
            self.schedule().run()
        self.connection.assert_not_called()
        self.dispatch.return_value.assert_not_called()

    def test_lost_launch_reply_probes_without_launching_twice(self):
        schedule = self.schedule()
        # A previous job's EXIT trap can briefly leave the shared slot busy.
        # Only the first absence may launch after that flag clears.
        with UploadQueue(self.journal, self.publish) as schedule.queue, \
                patch.object(stream, 'state', side_effect=['busy', 'absent', 'unknown', 'absent', 'running', '0']), \
                patch.object(stream, 'launch', side_effect=EOFError) as launch:
            schedule.run_job(self.job, True)
            launch.assert_called_once()
            self.assertEqual(self.connection.call_count, 2)
            self.assertTrue(schedule.queue.items()[-1].terminal)

    def test_running_job_that_disappears_is_not_fresh_work(self):
        schedule = self.schedule()
        with UploadQueue(self.journal, self.publish) as schedule.queue, \
                patch.object(stream, 'state', side_effect=['running'] + ['absent'] * 4), \
                patch.object(stream, 'launch') as launch:
            # No journal yet and preparation allowed new launches, but
            # seeing the remote worker running rules out a fresh start.
            self.job.spec['args'] = ['bench/neural/benchmark.py']
            with self.assertRaisesRegex(RuntimeError, 'Uncertain'):
                schedule.run_job(self.job, True)
        launch.assert_not_called()
        self.freeze.assert_not_called()

    def test_unacknowledged_launch_and_reattachment_are_bounded(self):
        for fresh in (False, True):
            schedule = self.schedule()
            with self.subTest(fresh=fresh), UploadQueue(self.journal, self.publish) as schedule.queue, \
                    patch.object(stream, 'state', side_effect=['absent'] * 5), \
                    patch.object(stream, 'launch', side_effect=TimeoutError) as launch:
                with self.assertRaisesRegex(RuntimeError, 'Uncertain'):
                    schedule.run_job(self.job, fresh)
                self.assertEqual(launch.call_count, int(fresh))
                self.assertEqual(schedule.queue.items(), [])
        self.freeze.assert_not_called()

    def test_reattach_checks_new_progress_and_reports_exit_before_join(self):
        schedule = self.schedule()
        schedule.period = 420
        prior = self.item(None, self.job, 1, 0, False)
        with UploadQueue(self.journal, self.publish) as schedule.queue:
            schedule.submit(prior).result()
        with UploadQueue(self.journal, self.publish) as schedule.queue, \
                patch.object(stream, 'state', side_effect=['running', '1']), \
                patch.object(stream.time, 'monotonic', side_effect=[0, 11, 12]), \
                patch.object(stream, 'launch') as launch:
            with self.assertRaisesRegex(RuntimeError, 'exited 1'):
                schedule.run_job(self.job, False)
            self.assertIn('worker exit a-0 1 ', (self.job.folder/'campaign.log').read_text())
        launch.assert_not_called()
        self.freeze.assert_called_once_with(unittest.mock.ANY, self.job, 2, 1, False)

    def test_lost_partial_reply_then_exit_keeps_step_and_orders_terminal_behind_partial(self):
        # The first SSH command may already have sealed step 1. Polling exit
        # first would incorrectly re-request step 1 as a terminal snapshot.
        attempts, published = [], []
        final = threading.Event()
        def freeze(ssh, job, step, previous, terminal):
            attempts.append((step, previous, terminal))
            if len(attempts) == 1:
                raise ConnectionResetError()
            if terminal:
                final.set()
            return self.item(ssh, job, step, previous, terminal)

        def dispatch(item):
            if not item.terminal:
                self.assertTrue(final.wait(5))
            published.append(item.step)
            return self.publish(item)

        self.freeze.side_effect = freeze
        schedule = self.schedule()
        with UploadQueue(self.journal, dispatch) as schedule.queue, \
                patch.object(stream, 'state', side_effect=['running', 'running', '0']), \
                patch.object(stream, 'launch') as launch:
            schedule.run_job(self.job, False)
        launch.assert_not_called()
        self.assertEqual(attempts, [(1, 0, False), (1, 0, False), (2, 1, True)])
        self.assertEqual(published, [1, 2])

    def test_partial_freeze_survives_controller_restart_before_terminal_status(self):
        old, new = self.schedule(), self.schedule()
        self.freeze.side_effect = RuntimeError('controller interrupted after seal')
        with UploadQueue(self.journal, self.publish) as old.queue, patch.object(stream, 'state', return_value='running'):
            with self.assertRaisesRegex(RuntimeError, 'controller interrupted'):
                old.run_job(self.job, True)
            self.assertEqual(old.queue.items(), [])
        self.freeze.side_effect = self.item
        with UploadQueue(self.journal, self.publish) as new.queue, \
                patch.object(stream, 'state', side_effect=['absent', '0']), patch.object(stream, 'launch') as launch:
            new.run_job(self.job, True)
            self.assertEqual([(x.step, x.terminal) for x in new.queue.items()], [(1, False), (2, True)])
        launch.assert_not_called()
        self.assertEqual([c.args[2:] for c in self.freeze.call_args_list],
                         [(1, 0, False), (1, 0, False), (2, 1, True)])

    def test_failed_intermediate_surfaces_on_poll_before_next_freeze(self):
        schedule = self.schedule()
        # The upload fails just after an intermediate snapshot. A long
        # period must not hide the error while the detached worker trains.
        with self.assertRaises(UploadFailed), \
                UploadQueue(self.journal, Mock(side_effect=ValueError('bad archive'))) as schedule.queue, \
                patch.object(stream.time, 'monotonic', side_effect=[0, 11, 12, 13]), \
                patch.object(stream, 'state', side_effect=['running', 'running']) as state, \
                patch.object(stream, 'launch') as launch:
            submit = schedule.submit

            def failed(item):
                future = submit(item)
                self.assertIsInstance(future.exception(timeout=5), UploadFailed)
                return future

            with patch.object(schedule, 'submit', failed), self.assertRaises(UploadFailed):
                schedule.run_job(self.job, False)
        state.assert_called_once()
        launch.assert_not_called()
        self.freeze.assert_called_once()
        self.assertEqual([(x.step, x.terminal) for x in schedule.queue.items()], [(1, False)])

    def test_terminal_failed_upload_retries_only_publication_on_restart(self):
        old, new = self.schedule(), self.schedule()
        with self.assertRaises(UploadFailed), \
                UploadQueue(self.journal, Mock(side_effect=ValueError('upload rejected'))) as old.queue, \
                patch.object(stream, 'state', return_value='0'):
            old.run_job(self.job, True)
        self.connection.reset_mock()
        publish = Mock(side_effect=self.publish)
        with UploadQueue(self.journal, publish) as new.queue:
            new.run_job(self.job, True)
        self.connection.assert_not_called()
        self.freeze.assert_called_once()
        publish.assert_called_once()
        self.assertEqual(publish.call_args.args[0], self.item(None, self.job, 1, 0, True))
        self.assertIn('a-0 completed 1 ', (self.job.folder / 'campaign.log').read_text())

    def test_restart_after_journal_append_ignores_only_the_sealed_step(self):
        schedule = self.schedule()
        path = self.job.folder / 'a-0.freezing'
        with UploadQueue(self.journal, self.publish) as schedule.queue, \
                patch.object(stream, 'state', return_value='0'):
            schedule.queue.submit(self.item(None, self.job, 1, 0, False)).result(timeout=5)
            for step, terminal in [(3, False), (0, False), (True, False), (2, 0)]:
                async_cloud._remember(path, dict(step=step, terminal=terminal))
                with self.subTest(step=step, terminal=terminal), self.assertRaises(ValueError):
                    schedule.run_job(self.job, False)
            self.connection.assert_not_called()
            async_cloud._remember(path, dict(step=1, terminal=False))
            schedule.run_job(self.job, False)
            self.freeze.assert_called_once()
            self.assertEqual(self.freeze.call_args.args[2:], (2, 1, True))
            self.assertFalse(path.exists())

    def test_reconciliation_rejects_wrong_receipt_even_without_notification(self):
        # A Future can swallow a callback error. A valid local payload and
        # matching SHA must not redeem an upload recorded under another step.
        schedule = self.schedule()
        def wrong_step(item):
            return dict(self.publish(item), step=item.step + 1)
        with UploadQueue(self.journal, wrong_step) as queue:
            for job in schedule.jobs.values():
                queue.submit(self.item(None, job, 1, 0, True))
        with patch.object(schedule, 'receipt'), self.assertRaisesRegex(ValueError, 'receipt'):
            schedule.run()
        self.connection.assert_not_called()
        item = self.item(None, self.job, 1, 0, True)
        for step, terminal in [(True, True), (1, 1)]:
            with self.assertRaisesRegex(ValueError, 'receipt'):
                schedule.log_receipt(item, dict(step=step, complete=terminal, sha256=item.digest))

    def test_remote_launch_claim_and_lane_are_bound_to_the_detached_command(self):
        with patch.object(stream.d, 'start') as start:
            stream.launch(None, self.job, self.ids[0])
        _, prefix, body, path = start.call_args.args
        self.assertEqual(path, 'reports/a-0')
        self.assertIn('mkdir .once-a-0 && ', prefix)
        self.assertIn('! test -e reports/a-0.exit', prefix)
        self.assertIn('! test -e reports/a-0.log', prefix)
        self.assertIn(f'CUDA_VISIBLE_DEVICES={self.ids[0]} ', prefix)
        self.assertIn('touch ' + self.job.directory + '/active0', body)
        self.assertIn('trap ', body)

    def test_crossed_lanes_duplicate_plans_and_duplicate_devices_refused(self):
        self.plans[0].reverse()
        with self.assertRaises(ValueError):
            self.schedule()
        self.plans[0].reverse()
        self.plans.append(self.plans[0])
        with self.assertRaises(ValueError):
            self.schedule()
        self.plans.pop()
        self.ids = (self.ids[0], self.ids[0])
        with self.assertRaises(ValueError):
            self.schedule()
        self.connection.assert_not_called()

    def test_journal_folder_and_storage_scope_must_match_the_pinned_plan(self):
        folder = self.job.folder
        root = folder.parent
        store = SimpleNamespace(run=root.name, root='private/cloud-a/scratch/v1/', bucket='fake', client=None)
        specs = [lane[0].spec for lane in self.plans[0]]
        groups = stream.d.partition(specs, [['a-0'], ['a-1']])
        with patch.object(stream.d, 'plan', return_value=(groups, self.job.key, [])):
            for key, attempt in [('c' * 64, folder), (self.job.key, self.plans[1][0][0].folder)]:
                with self.assertRaises(ValueError):
                    stream.jobs_for(root, key, attempt, store)
            jobs = stream.jobs_for(root, self.job.key, folder, store)
            for lane in jobs:
                job, = lane
                job.check(self.item(None, job, 1, 0, True))
            store.run = 'cloud-b'
            with self.assertRaises(ValueError):
                stream.jobs_for(root, self.job.key, folder, store)
