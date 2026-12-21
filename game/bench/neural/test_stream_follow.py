"""Exercise clean handoff and recovery on a local fake dual worker."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stream_follow as follow
from stream_follow import d


class ReporterTest(unittest.TestCase):
    def test_uses_startup_reader_only_after_completion_and_never_replaces_a_proof(self):
        with TemporaryDirectory() as name:
            for group, number in [('circuit', 851), ('relay', 859), ('stride', 900), ('forecast', 907)]:
                attempt = Path(name)/f'cloud-{group}-e{number}'/'attempt-example'
                attempt.mkdir(parents=True)
                proof = attempt/(group+'.verified.json')
                earlier = MagicMock(return_value={'games': 123})
                reader = SimpleNamespace(report=earlier)
                with patch.dict(sys.modules, {group+'_results': reader}):
                    publish = follow.terminal_reporter(attempt)
                    earlier.assert_not_called()
                    self.assertFalse(proof.exists())
                    reader.report = MagicMock(side_effect=AssertionError('Loaded a different reader at shutdown'))
                    self.assertEqual(publish(), {'games': 123})
                    earlier.assert_called_once_with(attempt)
                    earlier.return_value = {'games': 124}
                    with self.assertRaisesRegex(RuntimeError, 'Changed '+group+' proof'):
                        publish()
                    self.assertEqual(json.loads(proof.read_bytes()), {'games': 123})
            self.assertIsNone(follow.terminal_reporter(Path(name)/'other'/'attempt-example'))


class PreparationRetryTest(unittest.TestCase):
    def test_retry_stops_at_first_retirement_intent_or_sign_of_deployment(self):
        with TemporaryDirectory() as name:
            prior = Path(name).resolve()
            folder = prior/'successor'
            outbox = folder/'outbox'
            outbox.mkdir(parents=True)
            for file in ('selection.json', 'claimed.json', 'uploads.lock', 'outbox/uploads.lock'):
                (folder/file).touch()
            log = folder/'campaign.log'
            log.write_text(f'dual plan {prior.name} key\nattempt {folder}\n')
            follow.unstarted(folder, 'key', prior)
            for path in [prior/'retire-window.intent.json', prior/'retire-window.done.json',
                         folder/'staging.json', folder/'deployed.json', outbox/'uploads.json']:
                with self.subTest(file=path.name):
                    path.touch()
                    with self.assertRaises(RuntimeError):
                        follow.unstarted(folder, 'key', prior)
                    path.unlink()
            with log.open('a') as f:
                print('started new training', file=f)
            with self.assertRaises(RuntimeError):
                follow.unstarted(folder, 'key', prior)


class HandoffSpaceTest(unittest.TestCase):
    def setUp(self):
        self.queue = SimpleNamespace(check=MagicMock(), pending_bytes=2_000_000_000)
        self.schedule = SimpleNamespace(queue=self.queue)
        self.guard = MagicMock()
        self.read = self.enterContext(patch.object(d, 'execute'))
        self.sleep = self.enterContext(patch.object(follow.time, 'sleep'))

    def test_drain_can_free_enough_without_a_controller_restart(self):
        self.read.side_effect = ['11000000000', '11999999999', '12000000000']
        follow.wait_for_space(None, self.guard, self.schedule)
        self.assertEqual(self.sleep.call_count, 2)
        self.assertGreaterEqual(self.guard.call_count, 3)

    def test_never_admit_on_an_estimate_or_wait_after_the_last_upload(self):
        self.read.return_value = '11999999999'
        self.sleep.side_effect = lambda _: setattr(self.queue, 'pending_bytes', 0)
        with self.assertRaisesRegex(RuntimeError, 'Insufficient space'):
            follow.wait_for_space(None, self.guard, self.schedule)
        self.sleep.assert_called_once()
        self.read.side_effect = ['11999999999', '12000000000']
        follow.wait_for_space(None, self.guard, self.schedule)
        self.sleep.assert_called_once()

    def test_lease_loss_or_upload_failure_during_wait_blocks_deployment(self):
        self.read.side_effect = ['11000000000', '13000000000']
        self.queue.check.side_effect = [None, RuntimeError('failed upload')]
        with self.assertRaisesRegex(RuntimeError, 'failed upload'):
            follow.wait_for_space(None, self.guard, self.schedule)
        self.guard.side_effect = RuntimeError('lease')
        with self.assertRaisesRegex(RuntimeError, 'lease'):
            follow.wait_for_space(None, self.guard, self.schedule)
        self.assertEqual(self.read.call_count, 2)


class FollowTest(unittest.TestCase):
    def setUp(self):
        stack = self.enterContext(ExitStack())
        tmp = stack.enter_context(TemporaryDirectory())
        stack.callback(os.chdir, Path.cwd())
        os.chdir(tmp)
        self.root = Path('.neural/cloud-test').resolve()
        self.folder = self.root / ('attempt-' + 'a'*32)
        self.folder.mkdir(parents=True)
        self.receipt = self.root.parent / 'cloud-old' / ('attempt-' + 'b'*32) / 'lease.json'
        self.receipt.parent.mkdir(parents=True)
        self.key = '9'*64
        lease = dict(gpus=2, id=77, market='on-demand', observed=True, gpu='RTX 4090', deadline=time.time()+7200)
        self.receipt.write_text(json.dumps(lease))
        self.idle = self.receipt.with_suffix('.idle')
        self.ticket = d.lease.ticket(lease, None, 'host', 12)
        self.idle.write_text(json.dumps(self.ticket))
        self.hold = self.receipt.with_suffix('.stream')
        self.call = (self.folder, self.receipt, self.key, 77, Path('unused'))
        self.plan = [[(i, dict(name='job-' + str(i)))] for i in range(2)]
        store = SimpleNamespace(run=self.root.name, root='test/scratch/v1/', client=None, bucket='bucket')
        ssh = MagicMock()
        ssh.get_transport.return_value.get_remote_server_key.return_value.fingerprint = 'host'
        mock = lambda obj, name, value=None: stack.enter_context(patch.object(obj, name, return_value=value))
        mock(d.v, 'watching', True)
        d.v.keep_worker(self.receipt, lease)
        mock(d.lease, 'check', lease)
        mock(d, 'credentials', ('api', 'secret'))
        mock(d, 'archives', {'scratch': store})
        mock(d, 'check_archive_usage')
        self.prior = mock(d.QueueArchive, '_records', [])
        self.plan_mock = mock(d, 'plan', (self.plan, self.key, [self.receipt]))
        self.rent = mock(d.v, 'launch')
        self.release = mock(d.v, 'release')
        mock(d.v, 'Vast')
        mock(d.v, 'connect', ssh)
        mock(d, 'devices', ['gpu-a', 'gpu-b'])
        self.execute = mock(d, 'execute', '18000000000')
        self.stage = mock(d, 'stage_inputs', (ssh, object()))
        self.deploy = mock(d.queue, 'deploy', ssh)
        self.sample = mock(d, 'sample_start')
        mock(d, 'sample_read')
        self.schedule = mock(follow, 'Schedule')
        self.schedule.side_effect = self.fake_schedule
        self.error = None

    def fake_schedule(self, plans, devices, journal, session, guard, budget, prepare, finish, **options):
        def run():
            guard()
            self.assertTrue(self.hold.is_file())
            self.assertFalse(self.idle.exists())
            self.assertTrue(prepare(plans[0]))
            if self.error:
                raise self.error
            finish(plans[0])
            return {'a': {}, 'b': {}}
        return SimpleNamespace(run=run)

    def chained(self):
        second = self.root.parent / 'cloud-next' / ('attempt-' + 'e'*32)
        second.mkdir(parents=True)
        other = 'd' * 64
        self.plan_mock.side_effect = lambda root: (self.plan, self.key if root == self.root else other, [self.receipt])
        self.enterContext(patch.object(d, 'archives', side_effect=lambda run, secret: {
            'scratch': SimpleNamespace(run=run, root='test/scratch/v1/', client=None, bucket='bucket')}))
        return [(second, other)]

    def test_original_union_claim_can_only_stage_after_an_exact_completed_retirement(self):
        import rated_traffic
        import retire_rounds
        import tiling_plan
        import union_plan
        self.enterContext(patch.multiple(union_plan, TARGET=self.root, LAUNCH=self.key))
        self.enterContext(patch.object(rated_traffic, 'QuotedBudget'))
        after = tiling_plan.TARGET.resolve()/('attempt-'+'e'*32)
        after.mkdir(parents=True)
        old = tiling_plan.LAUNCH
        self.plan_mock.side_effect = lambda root: (self.plan, self.key if root == self.root else old, [self.receipt])
        d.lease._save_marker(after/'selection.json', follow.selection(after, self.receipt, old, 77))
        steps = follow.sequence(self.folder, self.key, after, ())
        campaign = follow.pin_sequence(steps, self.receipt, 77, write=True)
        d.lease.claim(d.v.Vast(), self.root, self.receipt, self.key, self.folder, gpus=2)
        d.lease.hold_stream(self.receipt, campaign, 'host', self.folder/'claimed.json')
        outbox = self.folder/'outbox'
        outbox.mkdir()
        for root in (self.folder, outbox):
            (root/'uploads.lock').touch()
        (self.folder/'campaign.log').write_text(f'dual plan {self.root.name} {self.key}\nattempt {self.folder}\n')
        intent = dict(launch=old, committed=False, seed=False, token='f'*64, total_bytes=4_631_660_000,
                      slots={s: dict(files=74, missing=0, bytes=2_315_830_000) for s in ('0', '1')})
        for name, value in [('retire-window.intent.json', intent), ('retire-window.done.json', dict(intent, committed=True)),
                            ('tiling.verified.json', {}), ('deployed.json', dict(key=old, attempt=after.name,
                                                                               devices=['gpu-a', 'gpu-b']))]:
            (after/name).write_text(json.dumps(value))
        for root, pins in [(self.folder, follow._UNION_PINS), (after, follow._TILING_PINS)]:
            self.enterContext(patch.dict(pins, {name: d.digest(root/name) for name in pins}))
        retire = self.enterContext(patch.object(retire_rounds, 'handoff', side_effect=AssertionError('re-retired')))
        claim = self.enterContext(patch.object(d.lease, 'claim', side_effect=AssertionError('reclaimed')))
        hold = self.enterContext(patch.object(d.lease, 'hold_stream', side_effect=AssertionError('recreated')))
        options = dict(after=after, quoted=True, retire_window=old, retry_after_retirement=True)
        for path in (self.hold, after/'retire-window.done.json'):
            raw = path.read_bytes()
            path.unlink()
            with self.subTest(missing=path.name), self.assertRaises(RuntimeError):
                follow.run(*self.call, **options)
            path.write_bytes(raw)
        for path in (after/'retire-window.intent.json', after/'retire-window.done.json', after/'deployed.json',
                     self.folder/'claimed.json', self.folder/'selection.json', self.folder/'campaign.log'):
            raw = path.read_bytes()
            path.write_bytes(raw+b' ')
            with self.subTest(path=path.name), self.assertRaises(RuntimeError):
                follow.run(*self.call, **options)
            path.write_bytes(raw)
        for path in (self.folder/'staging.json', self.folder/'deployed.json', outbox/'uploads.json', self.idle):
            path.touch()
            with self.subTest(path=path.name), self.assertRaises(RuntimeError):
                follow.run(*self.call, **options)
            path.unlink()
        with patch.object(d, 'devices', return_value=['gpu-b', 'gpu-a']), self.assertRaisesRegex(RuntimeError, 'devices'):
            follow.run(*self.call, **options)
        with (patch.object(follow, 'wait_for_space', side_effect=RuntimeError('full')),
              self.assertRaisesRegex(RuntimeError, 'full')):
            follow.run(*self.call, **options)
        self.stage.assert_not_called()
        follow.run(*self.call, **options)
        self.stage.assert_called_once()
        self.assertEqual(self.deploy.call_count, 2)
        self.assertTrue(self.idle.exists())
        for action in (retire, claim, hold, self.rent, self.release):
            action.assert_not_called()

    def test_multiple_plans_keep_separate_workspaces_and_one_claim_across_resume(self):
        then = self.chained()
        second, key = then[0]

        def schedule(plans, devices, journal, session, guard, budget, prepare, finish, **opts):
            def execute():
                self.assertTrue(opts['paired'])
                self.assertEqual(journal, self.folder / 'outbox')
                self.assertEqual([p[0][0].folder for p in plans], [self.folder, second])
                for plan in plans:
                    guard()
                    prepare(plan)
                    finish(plan)
                if self.error:
                    raise self.error
                return {}
            return SimpleNamespace(run=execute)

        self.schedule.side_effect = schedule
        self.error = OSError('transport')
        with self.assertRaisesRegex(OSError, 'transport'):
            follow.run(*self.call, then=then)
        self.assertTrue(self.hold.is_file())
        self.assertFalse(self.idle.exists())
        self.assertFalse((second / 'claimed.json').exists())
        self.assertEqual([c.args[3] for c in self.deploy.call_args_list],
                         [d.directory_for(k, str(s)) for k in (self.key, key) for s in (0, 1)])
        self.assertEqual(self.sample.call_count, 2)
        for path in (self.folder, second):
            self.assertIn(path.parent.name, (path / 'campaign.log').read_text())
        with self.assertRaisesRegex(RuntimeError, 'Changed sequence'):
            follow.run(*self.call)
        with self.assertRaisesRegex(RuntimeError, 'Changed sequence'):
            follow.run(second, self.receipt, key, 77, Path('unused'), after=self.folder)
        self.error = None
        follow.run(*self.call, then=then)
        self.assertEqual(self.deploy.call_count, 4)
        self.assertTrue(self.idle.exists())
        self.assertFalse(self.hold.exists())
        self.rent.assert_not_called()
        self.release.assert_not_called()

    def test_refuse_regrouping_prior_activity_or_duplicating_an_attempt(self):
        then = self.chained()
        with self.assertRaisesRegex(RuntimeError, 'distinct'):
            follow.run(*self.call, then=then * 2)
        (then[0][0] / 'claimed.json').touch()
        with self.assertRaisesRegex(RuntimeError, 'Unknown working directory'):
            follow.run(*self.call, then=then)
        self.assertTrue(self.idle.exists())
        self.deploy.assert_not_called()

    def test_reattach_only_on_original_lease_after_upload_failure(self):
        self.error = OSError('upload')
        with self.assertRaisesRegex(OSError, 'upload'):
            follow.run(*self.call)
        self.assertEqual(self.deploy.call_count, 2)
        self.assertTrue(self.hold.is_file())
        self.assertFalse(self.idle.exists())
        self.error = None
        follow.run(*self.call)
        self.assertEqual(self.deploy.call_count, 2)
        self.assertFalse(self.hold.exists())
        self.assertEqual(json.loads(self.idle.read_bytes()), self.ticket)
        with self.assertRaisesRegex(RuntimeError, 'already finished'):
            follow.run(*self.call)
        self.rent.assert_not_called()
        self.release.assert_not_called()

    def grouped(self):
        # Interleave the frozen job indices. Within each lane the paired
        # comparison consumes both outputs and has only a log of its own.
        jobs, lanes = [], [[], []]
        scripts = '.neural/recent-source/bench/neural/'
        for arm in ('base', 'recent', 'pair'):
            for slot, seed in enumerate(('recent-e', 'recent-f')):
                prefix = '.neural/' + seed
                base = prefix + '-scratch-base'
                if arm == 'pair':
                    name = seed + '-pair-base-recent'
                    args = [scripts+'fork_curve.py', base, prefix+'-scratch-recent', '--lane', 'scratch', '--json']
                    outputs = []
                else:
                    name = seed + '-scratch-' + arm
                    outputs = ['.neural/' + name]
                    args = [scripts+'scale.py', *outputs, '--control-cache', prefix+'-controls']
                    if arm == 'recent':
                        args.extend(['--initial-panels', base, '--fork-relation', 'recent'])
                jobs.append(dict(name=name, args=args, outputs=outputs))
                lanes[slot].append(name)
        d.queue.review(jobs)
        self.plan[:] = d.partition(jobs, lanes)
        return jobs

    def test_grouped_deploy_once_per_workspace_and_verify_both_on_reattach(self):
        jobs = self.grouped()
        self.error = OSError('interrupted during transfer')
        with self.assertRaisesRegex(OSError, 'interrupted during transfer'):
            follow.run(*self.call)
        self.assertEqual(self.prior.call_count, 2*len(jobs))
        self.assertEqual(self.deploy.call_count, 2)
        flags = []
        for slot, call in enumerate(self.deploy.call_args_list):
            directory = d.directory_for(self.key, str(slot))
            flags.append(directory + '/active' + str(slot))
            self.assertEqual(call.args[3], directory)
            self.assertEqual(call.args[5], jobs)
            self.assertEqual(call.kwargs['manifest'], f'uploaded-{slot}.sha256')
            pending = call.args[6]
            self.assertEqual([(i, spec) for i, spec, _, _ in pending], self.plan[slot])
            self.assertEqual([i for i, *_ in pending], [slot, slot+2, slot+4])
            for i, spec, archive, prior in pending:
                self.assertEqual(archive.scope, dict(run=self.root.name, job=spec['name'],
                                                     plan_sha256=self.key, version=1))
                self.assertIsNone(prior)
        self.assertEqual(self.sample.call_args.args[-1], flags)
        self.assertTrue(self.hold.exists())
        self.error = None
        self.execute.reset_mock()
        follow.run(*self.call)
        self.assertEqual(self.deploy.call_count, 2)
        self.stage.assert_called_once()
        checks = [c.args[1] for c in self.execute.call_args_list if 'sha256sum' in c.args[1]]
        self.assertEqual(len(checks), 2)
        for slot, command in enumerate(checks):
            self.assertIn(d.directory_for(self.key, str(slot)), command)
        self.assertFalse(self.hold.exists())
        self.assertTrue(self.idle.exists())

    def test_grouped_launch_rechecks_job_ownership_before_staging(self):
        self.grouped()
        def drift(plans, *args, **kwargs):
            first, second = plans[0]
            first[-1], second[-1] = second[-1], first[-1]
            return self.fake_schedule(plans, *args, **kwargs)
        self.schedule.side_effect = drift
        with self.assertRaisesRegex(RuntimeError, 'Changed job order or lane'):
            follow.run(*self.call)
        self.stage.assert_not_called()
        self.deploy.assert_not_called()
        self.assertTrue(self.hold.exists())
        self.assertFalse(self.idle.exists())

    def test_later_comparison_archive_rejects_claim_and_staging(self):
        jobs = self.grouped()
        self.prior.side_effect = [[]] * (len(jobs)-1) + [[{'complete': True}]]
        with self.assertRaisesRegex(RuntimeError, 'prior recovery'):
            follow.run(*self.call)
        self.assertTrue(self.idle.exists())
        self.assertFalse((self.folder / 'claimed.json').exists())
        self.prior.side_effect = [[]] * (2*len(jobs)-1) + [[{'complete': False}]]
        with self.assertRaisesRegex(RuntimeError, 'earlier generation'):
            follow.run(*self.call)
        self.stage.assert_not_called()
        self.deploy.assert_not_called()
        self.assertTrue(self.hold.exists())
        self.assertFalse(self.idle.exists())

    def test_interrupted_staging_refuses_any_later_lane_activity(self):
        jobs = self.grouped()
        self.deploy.side_effect = [MagicMock(), EOFError('staging')]
        with self.assertRaisesRegex(EOFError, 'staging'):
            follow.run(*self.call)
        self.deploy.reset_mock(side_effect=True)
        self.stage.reset_mock()
        def inspect(ssh, command):
            if '.once-' in command:
                slot = int('active1' in command)
                for _, spec in self.plan[slot]:
                    name = spec['name']
                    for marker in ('.once-'+name, 'reports/'+name+'.log', 'reports/'+name+'.exit'):
                        self.assertIn('test ! -e ' + marker, command)
                if 'reports/' + jobs[-1]['name'] + '.exit' in command:
                    raise RuntimeError('prior comparison exit')
            return '18000000000'
        self.execute.side_effect = inspect
        with self.assertRaisesRegex(RuntimeError, 'prior comparison exit'):
            follow.run(*self.call)
        self.stage.assert_not_called()
        self.deploy.assert_not_called()
        self.assertTrue(self.hold.exists())
        self.assertFalse(self.idle.exists())

    def test_recover_second_lane_staging_failure_without_reclaiming_the_worker(self):
        self.deploy.side_effect = [MagicMock(), EOFError('staging')]
        with self.assertRaisesRegex(EOFError, 'staging'):
            follow.run(*self.call)
        self.assertTrue(self.hold.is_file())
        self.assertFalse((self.folder / 'deployed.json').exists())
        self.deploy.side_effect = None
        follow.run(*self.call)
        self.assertEqual([call.args[9] for call in self.deploy.call_args_list], [False, False, True, True])
        self.assertTrue(self.idle.exists())

    def test_interrupted_idle_publication_can_resume_with_the_original_claim(self):
        save = d.lease._save_marker
        def interrupt(path, data):
            if path == self.idle:
                raise OSError('write interrupted')
            save(path, data)
        with patch.object(d.lease, '_save_marker', side_effect=interrupt):
            with self.assertRaisesRegex(OSError, 'write interrupted'):
                follow.run(*self.call)
        self.assertFalse(self.idle.exists())
        self.assertFalse(self.hold.exists())
        follow.run(*self.call)
        self.assertTrue(self.idle.exists())
        self.assertEqual(self.deploy.call_count, 2)

    def test_waiter_does_not_race_a_published_but_held_idle_ticket(self):
        self.hold.touch()
        with patch.object(d.queue.time, 'sleep', side_effect=lambda _: self.hold.unlink()) as wait:
            d.queue.wait_for_idle(self.receipt, self.root)
        wait.assert_called_once()

    def earlier(self):
        attempt = self.root.parent / 'cloud-prior' / ('attempt-' + 'c'*32)
        attempt.mkdir(parents=True)
        prior = follow.selection(attempt, self.receipt, self.key, 77)
        d.lease._save_marker(attempt / 'selection.json', dict(prior, after={'older': True}))
        return attempt

    def campaign(self):
        members = []
        keys = {self.root: self.key}
        for letter in 'cde':
            folder = self.root.parent / ('cloud-' + letter) / ('attempt-' + letter*32)
            folder.mkdir(parents=True)
            keys[folder.parent] = letter*64
            members.append((folder, keys[folder.parent]))
        self.plan_mock.side_effect = lambda root: (self.plan, keys[root], [self.receipt])
        return follow.sequence(*members[0], None, members[1:])

    def test_after_rejects_nonhead_before_pinning_and_accepts_the_campaign_claim(self):
        plans = self.campaign()
        (head, key, _), (middle, mid_key, _), (tail, _, _) = plans
        pin = follow.pin_sequence(plans, self.receipt, 77, write=True)
        with patch.object(follow.time, 'sleep', side_effect=AssertionError('unexpected wait')):
            for member in (middle, tail):
                with self.assertRaises(RuntimeError) as error:
                    follow.run(*self.call, after=member)
                self.assertIn('--after ' + str(head), str(error.exception))
        self.assertFalse((self.folder / 'selection.json').exists())
        self.assertTrue(self.idle.exists())
        self.schedule.assert_not_called()
        # Within the group the third plan still stages from the second.
        self.assertEqual(follow.pin_sequence(plans, self.receipt, 77, write=False), pin)
        (head.parent / 'inputs.tar.gz').write_bytes(b'input')
        self.assertEqual(follow.staging_bases(tail, self.receipt, 77, middle),
                         [(middle.parent, mid_key), (head.parent, key)])
        d.lease.claim(None, head.parent, self.receipt, key, head, gpus=2)
        d.lease._save_marker(self.idle, self.ticket)
        follow.run(*self.call, after=head)
        self.assertTrue((self.folder / 'claimed.json').is_file())
        self.assertEqual(self.stage.call_args.kwargs['bases'], [(head.parent, key)])

    def test_campaign_bound_during_wait_stops_a_nonhead_follower(self):
        plans = self.campaign()
        head, tail = plans[0][0], plans[-1][0]
        # Simulate the interval between publishing selections and sequence.json.
        for plan in plans:
            follow.pin_sequence([plan], self.receipt, 77, write=True)
        def bind(delay):
            self.assertEqual(delay, 5)
            self.assertFalse((tail / 'sequence.json').exists(), 'kept waiting for an impossible claim')
            follow.pin_sequence(plans, self.receipt, 77, write=True)
        with patch.object(follow.time, 'sleep', side_effect=bind) as wait:
            with self.assertRaises(RuntimeError) as error:
                follow.run(*self.call, after=tail)
        wait.assert_called_once()
        self.assertIn('--after ' + str(head), str(error.exception))
        self.assertTrue(self.idle.exists())
        self.assertFalse((self.folder / 'claimed.json').exists())
        self.assertEqual(json.loads((self.folder / 'selection.json').read_bytes())['after']['attempt'], tail.name)
        self.schedule.assert_not_called()

    def test_after_checks_the_original_selection_digest_in_the_sequence(self):
        plans = self.campaign()
        follow.pin_sequence(plans, self.receipt, 77, write=True)
        head = plans[0][0]
        # Even an equivalent JSON spelling is a different pinned selection.
        with (head / 'selection.json').open('ab') as out:
            out.write(b' ')
        with self.assertRaisesRegex(RuntimeError, 'does not match its sequence'):
            follow.predecessor(self.folder, self.receipt, 77, head)

    def test_ordered_queue_skips_first_ticket_and_waits_for_predecessor_to_finish(self):
        prior = self.earlier()
        def progress(delay):
            if delay == 5:
                self.assertTrue(self.idle.exists())
                d.lease.claim(None, prior.parent, self.receipt, self.key, prior, gpus=2)
            else:
                self.assertEqual(delay, 10)
                self.assertFalse(self.idle.exists())
                d.lease._save_marker(self.idle, self.ticket)
        with patch.object(follow.time, 'sleep', side_effect=progress) as wait:
            follow.run(*self.call, after=prior)
        self.assertEqual(wait.call_count, 2)
        self.assertTrue((prior / 'claimed.json').exists())
        self.assertEqual(self.stage.call_args.kwargs['bases'], [(prior.parent, self.key)])
        self.assertTrue((self.folder / 'claimed.json').exists())
        self.assertEqual(self.deploy.call_count, 2)
        self.rent.assert_not_called()
        self.release.assert_not_called()

    def test_wrong_owner_cannot_issue_an_ordered_handoff_even_with_same_ticket(self):
        prior = self.earlier()
        d.lease._save_marker(prior / 'claimed.json', self.ticket)
        d.lease._save_marker(self.receipt.with_suffix('.owner'), {'claimed': 'another'})
        with self.assertRaisesRegex(RuntimeError, 'Different predecessor'):
            follow.run(*self.call, after=prior)
        self.assertTrue(self.idle.exists())
        self.assertFalse((self.folder / 'claimed.json').exists())
        self.deploy.assert_not_called()

    def test_use_older_checked_actor_inputs_after_an_unrelated_training_plan(self):
        earlier = self.earlier()
        earlier.parent.joinpath('inputs.tar.gz').write_bytes(b'prior')
        middle = self.root.parent / 'cloud-middle' / ('attempt-' + 'd'*32)
        middle.mkdir(parents=True)
        for left, right in ((earlier, middle), (middle, self.folder)):
            record = follow.selection(right, self.receipt, self.key, 77)
            record['after'] = follow.predecessor(right, self.receipt, 77, left)
            d.lease._save_marker(right / 'selection.json', record)
        def bases():
            return follow.staging_bases(self.folder, self.receipt, 77, middle)
        expected = [(middle.parent, self.key), (earlier.parent, self.key)]
        self.assertEqual(bases(), expected)
        prior = follow.predecessor(self.folder, self.receipt, 77, middle)

        def preflight():
            return follow.check_bases(self.folder, self.receipt, 77, middle, prior)

        self.assertEqual(preflight(), expected)
        with (earlier / 'selection.json').open('ab') as out:
            out.write(b' ')
        with self.assertRaisesRegex(RuntimeError, 'Earlier input plan changed'):
            bases()
        with self.assertRaisesRegex(RuntimeError, 'Earlier input plan changed'):
            preflight()
        earlier.parent.joinpath('inputs.tar.gz').unlink()
        self.assertEqual(bases(), [(middle.parent, self.key)])

    def test_reject_wrong_host_prior_data_or_plan_change_before_claim(self):
        with self.assertRaisesRegex(RuntimeError, 'lease'):
            follow.run(*self.call[:3], 99, self.call[-1])
        self.prior.return_value = [{'complete': False}]
        with self.assertRaisesRegex(RuntimeError, 'prior recovery'):
            follow.run(*self.call)
        self.prior.return_value = []
        def change(*args):
            self.plan_mock.return_value = self.plan, 'f'*64, []
        with patch.object(d.queue, 'wait_for_idle', side_effect=change):
            with self.assertRaisesRegex(RuntimeError, 'pinned'):
                follow.run(*self.call)
        self.assertTrue(self.idle.exists())
        self.assertFalse(self.hold.exists())
        self.schedule.assert_not_called()
        self.rent.assert_not_called()
        self.release.assert_not_called()
