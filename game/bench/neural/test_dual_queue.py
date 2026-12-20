"""Check dispatch, recovery and handoff with no worker, GPU or provider access."""
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import threading
import unittest
from unittest.mock import MagicMock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue as q


IDS = ['GPU-' + c * 8 + '-' + c * 4 + '-' + c * 4 + '-' + c * 4 + '-' + c * 12 for c in 'ab']
LISTING = '\n'.join(f'{uid}, NVIDIA GeForce RTX 4090' for uid in reversed(IDS))


def job(name, *extra):
    folder = '.neural/' + name
    return dict(name=name, args=['.neural/work-source/bench/neural/native_trial.py', folder, *extra],
                outputs=[folder])


class DualQueueTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name) / 'dual'
        self.folder = self.root / 'attempt-test'
        self.folder.mkdir(parents=True)
        self.receipt = self.folder / 'lease.json'
        self.receipt.write_text(json.dumps(dict(gpu='RTX 4090', gpus=2)))
        self.jobs = [job('aa'), job('bb'), job('cc'), job('dd')]
        self.lanes = [['aa', 'cc'], ['bb', 'dd']]
        self.groups = q.partition(self.jobs, self.lanes)

    def test_rejects_reordered_missing_or_shared_jobs_and_cross_lane_dependencies(self):
        for lanes in ([['cc', 'aa'], ['bb', 'dd']], [['aa'], ['bb', 'dd']],
                      [['aa', 'cc'], ['aa', 'bb', 'dd']], [[], ['aa', 'bb', 'cc', 'dd']]):
            with self.subTest(lanes=lanes), self.assertRaises(ValueError):
                q.partition(self.jobs, lanes)
        for first, second in (
            (job('aa'), dict(job('bb'), outputs=['.neural/aa'])),
            (job('aa', '--control-cache', '.neural/common'), job('bb', '--control-cache', '.neural/common')),
            (job('aa'), job('bb', '--checkpoint', '.neural/aa/trial/0000.pt')),
            (job('aa', '--checkpoint', '.neural/bb/model.pt'), job('bb')),
            (job('aa', '--checkpoint', './.neural/bb/model.pt'), job('bb')),
        ):
            with self.subTest(second=second), self.assertRaises(ValueError):
                q.partition([first, second], [['aa'], ['bb']])
        self.jobs[2]['args'].extend(['--checkpoint', '.neural/aa/model.pt'])
        self.assertEqual(q.partition(self.jobs, self.lanes)[0][1][0], 2)

    def test_gpu_mapping_refuses_duplicate_identity_wrong_model_or_missing_device(self):
        for listing in (LISTING.replace(IDS[1], IDS[0]), LISTING.replace('4090', '5090', 1),
                        LISTING.splitlines()[0]):
            with patch.object(q, 'execute', return_value=listing), self.assertRaises(RuntimeError):
                q.devices(None, 'RTX 4090')

    def test_next_dual_queue_requires_unchanged_plan_and_known_dual_worker(self):
        with patch.object(q, 'HERE', self.root.parent / 'bench/neural'), \
                patch.object(q, 'plan', return_value=([], 'first', [])) as plan, \
                patch.object(q.queue, 'wait_for_idle') as wait, patch.object(q, 'credentials') as auth:
            root = self.root.parent / '.neural' / 'next'
            for params in ({}, dict(follow=True, reuse=self.receipt)):
                with self.assertRaisesRegex(ValueError, 'settings'):
                    q.run(root, None, ceiling=.85, wait_idle=True, **params)
            self.receipt.write_text('{"gpus":1}')
            with self.assertRaisesRegex(ValueError, 'dual worker'):
                q.run(root, None, ceiling=0, reuse=self.receipt, wait_idle=True)
            wait.assert_not_called()
            self.receipt.write_text('{"gpus":2}')
            plan.side_effect = [([], 'first', []), ([], 'changed', [])]
            with self.assertRaisesRegex(ValueError, 'Queue changed'):
                q.run(root, None, ceiling=0, reuse=self.receipt, wait_idle=True)
            wait.assert_called_once_with(self.receipt, root)
            auth.assert_not_called()

    def test_sequence_pins_every_queue_and_requires_the_original_idle_lease(self):
        base = q.HERE.parents[1] / '.neural'
        roots = [base / 'board-test', base / 'heads-test']
        idle = self.receipt.with_suffix('.idle')
        with patch.object(q, 'plan', side_effect=lambda p: ([], p.name, [])), patch.object(q, 'run') as run:
            with self.assertRaises(ValueError):
                q.sequence([roots[0], roots[0]], None, self.receipt)
            run.assert_not_called()
            with self.assertRaisesRegex(RuntimeError, 'handoff'):
                q.sequence(roots, None, self.receipt)
            self.assertEqual(run.call_count, 1)
            idle.touch()
            run.reset_mock()
            q.sequence(roots, None, self.receipt)
            self.assertEqual([c.args[0] for c in run.call_args_list], roots)
            for root, call in zip(roots, run.call_args_list, strict=True):
                self.assertEqual(call.kwargs, dict(ceiling=0., reuse=self.receipt, wait_idle=True,
                                                  expected=root.name, bases=[]))
            run.reset_mock()
            q.sequence(roots, None, self.receipt, input_delta=True)
            self.assertEqual([c.kwargs['bases'] for c in run.call_args_list], [[], [(roots[0], roots[0].name)]])
            run.reset_mock()
            run.side_effect = lambda *a, **kw: self.receipt.write_text('{"gpus":2,"id":99}')
            with self.assertRaisesRegex(RuntimeError, 'original'):
                q.sequence(roots, None, self.receipt)
            self.assertEqual(run.call_count, 1)

    def test_base_only_plans_are_pinned_but_never_launched(self):
        base = q.HERE.parents[1] / '.neural'
        inputs = [base / f'old-{i}' for i in range(4)]
        targets = [base / 'next', base / 'last']
        self.receipt.with_suffix('.idle').touch()
        with patch.object(q, 'plan', side_effect=lambda p: ([], p.name, [])), patch.object(q, 'run') as run:
            for paths in (inputs + [base / 'extra'], [targets[0]], [inputs[0], inputs[0]]):
                with self.assertRaises(ValueError):
                    q.sequence(targets, None, self.receipt, input_delta=True, input_bases=paths)
            run.assert_not_called()
            q.sequence(targets, None, self.receipt, input_delta=True, input_bases=inputs)
            self.assertEqual([c.args[0] for c in run.call_args_list], targets)
            for i, call in enumerate(run.call_args_list):
                expected = (inputs + targets[:i])[-4:]
                self.assertEqual(call.kwargs['bases'], [(p, p.name) for p in expected])

    def test_edited_followup_plan_rejected_before_credentials_or_wait(self):
        root = q.HERE.parents[1] / '.neural' / 'heads-test'
        with patch.object(q, 'plan', return_value=([], 'changed', [])), \
                patch.object(q.queue, 'wait_for_idle') as wait, patch.object(q, 'credentials') as auth:
            with self.assertRaisesRegex(ValueError, 'sequence'):
                q.run(root, None, ceiling=0, reuse=self.receipt, wait_idle=True, expected='original')
            wait.assert_not_called()
            auth.assert_not_called()

    def fixture(self):
        archive = self.root / 'inputs.tar.gz'
        archive.write_bytes(b'frozen queue')
        (self.root / 'jobs.json').write_text(json.dumps(dict(
            version=1, image=q.IMAGE, jobs=self.jobs, inputs=q.digest(archive))))
        (self.root / 'lanes.json').write_text(json.dumps(self.lanes))
        return q.plan(self.root)

    def test_verified_prestage_does_not_spend_another_transfer_allowance(self):
        _, key, _ = self.fixture()
        ssh, budget = MagicMock(), MagicMock()
        with patch.object(q, 'execute', side_effect=['', 'verified']) as check, \
                patch.object(q, 'workspace') as rotate, patch.object(q, 'stage') as upload:
            link, seed = q.stage_inputs(None, ssh, self.root, key, True, budget)
        self.assertIs(link, ssh)
        self.assertEqual(seed.sha256, q.digest(self.root / 'inputs.tar.gz'))
        self.assertIn(seed.sha256 + '  inputs.tar.gz', check.call_args.args[1])
        rotate.assert_not_called()
        upload.assert_not_called()
        budget.reserve.assert_not_called()

    def run_lanes(self, failures=None, follow=False, setup_failure=False, single=False, restored=None,
                  inspections=None):
        # Both first jobs must enter snapshot_job together. A serial dispatcher
        # fails the bounded barrier instead of passing on sequential mock calls.
        _, self.key, self.payload = self.fixture()
        barrier = threading.Barrier(1 if single else 2, timeout=5)
        pending = [[(i, j, object(), None) for i, j in lane] for lane in self.groups]
        if single:
            pending[0] = []
        self.seen = {}
        self.clients = []
        self.transfers, self.commands = {}, {}

        def connect(**kwargs):
            client = MagicMock()
            self.clients.append(client)
            return client

        def stage(c, client, directory, inputs, *, budget):
            self.assertNotIn(directory, self.transfers)
            self.transfers[directory] = (inputs, budget)
            budget.reserve(sum(p.stat().st_size for p, _ in inputs))
            return client, [f'{q.digest(p)}  {name}' for p, name in inputs]

        def execute(client, command):
            self.commands[client] = command
            if setup_failure and IDS[0] in command:
                raise EOFError('setup')
            return ''

        def snapshot(_, client, prefix, directory, folder, i, item, archive, previous, **kw):
            self.seen[i] = (client, prefix, directory, item['name'], kw)
            if i < 2:
                barrier.wait()
            if failures and i in failures:
                raise failures[i]
            return client

        with patch.object(q, 'execute', return_value=LISTING) as remote, \
                patch.object(q, 'workspace') as workspace, patch.object(q, 'stage', side_effect=stage), \
                patch.object(q, 'sample_start', side_effect=lambda c, ssh, *rest: ssh) as sampler, \
                patch.object(q, 'sample_read') as samples, \
                patch.object(q.queue, 'workspace') as lane_workspace, patch.object(q.queue, 'stage', side_effect=stage), \
                patch.object(q.queue, 'execute', side_effect=execute), \
                patch.object(q.queue, 'deploy', wraps=q.queue.deploy) as deploy, \
                patch.object(q.queue, 'check_detached', side_effect=inspections) as inspect, \
                patch.object(q.queue, 'snapshot_job', autospec=True, side_effect=snapshot), \
                redirect_stdout(io.StringIO()):
            q.parallel(connect, self.receipt, self.root, self.folder, self.groups, self.key, self.payload, pending,
                       restored or {}, follow or bool(restored), follow)
        self.assertTrue(samples.call_args.kwargs['finish'])
        self.assertEqual(sampler.call_args.args[3], IDS)
        for i in range(2):
            if pending[i]:
                self.assertEqual(sampler.call_args.args[5][i], self.seen[i][4]['busy_flag'])
        if single or follow:
            workspace.assert_not_called()
        else:
            self.assertEqual(workspace.call_args.args[-1], ['inputs.tar.gz'] if restored else [])
            self.assertEqual([c.args[-1] for c in lane_workspace.call_args_list], [[], []])
            self.assertTrue(any('sha256sum -c' in c.args[1] for c in remote.call_args_list))
        return deploy, inspect, sampler.call_args.args[2]

    def test_concurrent_jobs_have_distinct_pinned_devices_workspaces_and_busy_markers(self):
        deploy, inspect, telemetry = self.run_lanes()
        inspect.assert_not_called()
        self.assertEqual({c.kwargs['manifest'] for c in deploy.call_args_list},
                         {'uploaded-0.sha256', 'uploaded-1.sha256'})
        self.assertEqual(len(self.clients), 3)
        self.assertIsNot(self.seen[0][0], self.seen[1][0])
        self.assertEqual(len({self.seen[0][2], self.seen[1][2], telemetry}), 3)
        for slot, lane in enumerate(self.lanes):
            self.assertEqual([row[3] for i, row in self.seen.items() if i % 2 == slot], lane)
            for i in (slot, slot+2):
                client, prefix, directory, _, kw = self.seen[i]
                self.assertIs(client, self.seen[slot][0])
                self.assertIsNot(client, self.clients[0])
                self.assertEqual(directory, self.seen[slot][2])
                self.assertIn(f'cd {directory} && export CUDA_VISIBLE_DEVICES={IDS[slot]} ', prefix)
                self.assertEqual(kw['busy_flag'], f'{directory}/active{slot}')
                self.assertFalse(kw['attached'])
                self.assertIs(kw['budget'], self.seen[0][4]['budget'])

    def test_follow_never_redeploys_and_only_attaches_to_first_pending_job(self):
        deploy, inspect, _ = self.run_lanes(follow=True)
        deploy.assert_not_called()
        self.assertFalse(self.transfers)
        self.assertEqual(inspect.call_count, 2)
        self.assertEqual([self.seen[i][4]['attached'] for i in range(4)], [True, True, False, False])

    def test_retry_detached_inspection_without_rerunning_either_job(self):
        deploy, inspect, _ = self.run_lanes(follow=True, inspections=[EOFError(), None, None])
        deploy.assert_not_called()
        self.assertEqual(inspect.call_count, 3)
        self.assertEqual(len(self.clients), 4)
        self.assertEqual([self.seen[i][4]['attached'] for i in range(4)], [True, True, False, False])

    def test_two_recovering_lanes_upload_once_and_verify_separate_inputs_and_checkpoints(self):
        restored = {k: self.folder / f'{k}.tar.gz' for k in ('aa', 'bb')}
        for k, path in restored.items():
            path.write_bytes(k.encode())
        self.run_lanes(restored=restored)
        shared = q.directory_for(self.key, 'inputs')
        archive, *rest = self.payload
        budget = self.seen[0][4]['budget']
        self.assertEqual(self.transfers[shared], ([(archive, archive.name)], budget))
        expected = archive.stat().st_size
        for slot, path in enumerate(restored.values()):
            client, _, directory, _, _ = self.seen[slot]
            files = [*rest, path]
            self.assertEqual(self.transfers[directory], ([(p, p.name) for p in files], budget))
            expected += sum(p.stat().st_size for p in files)
            checks = '\n'.join(f'{q.digest(p)}  {p.name}' for p in [archive, *files])
            self.assertEqual((self.folder / f'uploaded-{slot}.sha256').read_text(), checks + '\n')
            command = self.commands[client]
            self.assertIn(f'! test -L {shared}/inputs.tar.gz', command)
            self.assertIn(f'cp -PT --remove-destination -- {shared}/inputs.tar.gz inputs.tar.gz', command)
            self.assertIn(f"! test -L inputs.tar.gz && echo '{checks}' | sha256sum -c --quiet - && "
                          f"tar xzf inputs.tar.gz && tar xzf {path.name}", command)
        self.assertEqual(budget.reserve(0), expected)

    def test_single_pending_lane_uses_direct_upload(self):
        self.run_lanes(single=True)
        directory = self.seen[1][2]
        self.assertEqual(list(self.transfers), [directory])
        self.assertEqual(self.transfers[directory][0], [(p, p.name) for p in self.payload])

    def test_seed_rejects_plan_and_archive_drift_before_any_deployment(self):
        _, key, payload = self.fixture()
        with patch.object(q, 'workspace'), patch.object(q, 'execute') as execute, \
                patch.object(q, 'stage', return_value=(None, ['0' * 64 + '  inputs.tar.gz'])) as stage:
            with self.assertRaisesRegex(ValueError, 'during staging'):
                q.stage_inputs(None, None, self.root, key, False, None)
            self.assertFalse(any('sha256sum' in c.args[1] for c in execute.call_args_list))
            payload[0].write_bytes(b'different')
            with self.assertRaisesRegex(ValueError, 'inputs have changed'):
                q.stage_inputs(None, None, self.root, key, False, None)
            payload[1].write_text(json.dumps(dict(version=1, image=q.IMAGE, jobs=self.jobs,
                                                  inputs=q.digest(payload[0]))))
            with self.assertRaisesRegex(ValueError, 'Changed dual plan'):
                q.stage_inputs(None, None, self.root, key, False, None)
            stage.assert_called_once()

    def test_rebuilt_queue_still_requires_full_hash_and_falls_back_on_a_cache_miss(self):
        _, key, payload = self.fixture()
        sha = q.digest(payload[0])
        bases = [(self.root.parent / 'base', 'before')]
        for hit in (True, False):
            checks = [sha + '  inputs.tar.gz']
            with (patch.object(q, 'workspace'), patch.object(q, 'execute') as execute,
                  patch.object(q, 'stage_delta', return_value=('after', checks if hit else None)) as delta,
                  patch.object(q, 'stage', return_value=('after', checks)) as stage):
                _, seed = q.stage_inputs(None, 'ssh', self.root, key, True, 'ledger', bases)
                delta.assert_called_once_with(None, 'ssh', seed.directory, payload[0], sha, bases, 'ledger')
                if hit:
                    stage.assert_not_called()
                else:
                    stage.assert_called_once_with(None, 'after', seed.directory, [(payload[0], 'inputs.tar.gz')],
                                                  budget='ledger')
                self.assertIn(f"echo '{sha}  inputs.tar.gz' | sha256sum -c --quiet -", execute.call_args.args[1])

    def test_endpoint_reuse_keeps_session_and_respects_partial_or_published_inputs(self):
        import circuit_delta
        folder = q.directory_for('f'*64, 'inputs')
        archive = Path('.neural/cloud-circuit-e851/inputs.tar.gz')
        opts = (None, 'old', folder, archive, 'a'*64, [], object())
        for exists, checks in [('resume', None), ('', ['ready']), ('', None)]:
            with (patch.object(q, 'execute', side_effect=[exists, 'resume']) as execute,
                  patch.object(circuit_delta, 'stage_delta', return_value=('new', checks)) as reuse):
                result = q.stage_delta(*opts)
                if exists:
                    reuse.assert_not_called()
                    self.assertEqual(result, ('old', None))
                else:
                    reuse.assert_called_once_with(*opts)
                    self.assertEqual(result, ('new', checks))
                    if checks is None:
                        self.assertEqual(execute.call_args.args[0], 'new')

    def test_input_delta_keeps_partial_upload_and_checks_earlier_identity(self):
        _, key, payload = self.fixture()
        with (patch.object(q, 'execute', return_value='resume') as execute,
              patch.object(q, 'stage') as stage):
            params = (None, 'ssh', q.directory_for(key, 'inputs'), payload[0], q.digest(payload[0]),
                      [(self.root, 'changed')], None)
            self.assertEqual(q.stage_delta(*params), ('ssh', None))
            execute.return_value = ''
            with self.assertRaisesRegex(ValueError, 'Earlier queue changed'):
                q.stage_delta(*params)
            stage.assert_not_called()

    def test_relay_cache_miss_keeps_generic_fallback_and_respects_an_interrupted_upload(self):
        import circuit_delta
        folder = q.directory_for('f'*64, 'inputs')
        archive = Path('.neural/cloud-relay-e859/inputs.tar.gz')
        opts = (None, 'ssh', folder, archive, 'a'*64, [(self.root, 'other')], None)
        with (patch.object(q, 'execute', side_effect=['resume', '', '', '', '', '']),
              patch.object(circuit_delta, 'stage_delta', wraps=circuit_delta.stage_delta) as route,
              patch.object(q, 'plan', return_value=(None, 'other')) as prior,
              patch.object(q, 'digest', return_value='e'*64)):
            self.assertEqual(q.stage_delta(*opts), ('ssh', None))
            route.assert_not_called()
            prior.assert_not_called()
            self.assertEqual(q.stage_delta(*opts), ('ssh', None))
            route.assert_called_once_with(*opts)
            prior.assert_called_once_with(self.root)

    def test_delta_uses_pinned_sources_and_retains_budget_and_reconnected_transport(self):
        _, key, payload = self.fixture()
        archive = self.root / 'next.tar.gz'
        archive.write_bytes(b'x' * 65536)
        expected = q.digest(archive)
        folder = q.directory_for('next', 'inputs')
        source = q.directory_for(key, 'inputs') + '/inputs.tar.gz'
        ledger = q.TransferBudget(self.receipt)

        def prepare(target, bases, wire):
            self.assertEqual((target, bases), (archive, payload[:1]))
            wire.write_bytes(b'compressed')
            return dict(sha256=expected, bundle_size=10, bundle_sha256=q.digest(wire))

        def upload(connect, ssh, destination, parts, *, budget):
            self.assertEqual((ssh, destination, budget), ('old', folder, ledger))
            self.assertEqual([name for _, name in parts], ['input_delta.py', 'members.delta'])
            return 'new', [f'{q.digest(path)}  {name}' for path, name in parts]

        for error in (None, RuntimeError('incompatible compressor')):
            with (patch('input_delta.prepare', side_effect=prepare),
                  patch.object(q, 'execute', side_effect=['', 'cached', error]) as execute,
                  patch.object(q, 'stage', side_effect=upload)):
                ssh, result = q.stage_delta(None, 'old', folder, archive, expected, [(self.root, key)], ledger)
                self.assertEqual(ssh, 'new')
                self.assertEqual(result, None if error else [expected + '  inputs.tar.gz'])
                command = execute.call_args.args
                self.assertEqual(command[0], 'new')
                self.assertIn('sha256sum -c --quiet', command[1])
                self.assertTrue(command[1].endswith('members.delta inputs.tar.gz ' + source))

    def test_cache_miss_tries_verified_slot_inputs_before_upload(self):
        _, key, payload = self.fixture()
        target = self.root / 'next.tar.gz'
        target.write_bytes(b'next')
        expected = q.digest(target)
        args = (None, 'ssh', q.directory_for('next', 'inputs'), target, expected, [(self.root, key)], None)
        with (patch.object(q, 'execute', side_effect=['', '', '', 'cached']) as execute,
              patch('input_delta.prepare', side_effect=ValueError('reached preparation')),
              patch.object(q, 'stage') as stage):
            with self.assertRaisesRegex(ValueError, 'reached preparation'):
                q.stage_delta(*args)
            for i, label in enumerate(('inputs', '0', '1'), 1):
                cmd = execute.call_args_list[i].args[1]
                self.assertIn(q.directory_for(key, label) + '/inputs.tar.gz', cmd)
                self.assertIn(q.digest(payload[0]), cmd)
                self.assertIn('sha256sum', cmd)
            stage.assert_not_called()

    def test_seed_remote_checksum_failure_is_a_repairable_setup_failure(self):
        groups, key, payload = self.fixture()
        pending = [[(i, j, object(), None) for i, j in lane] for lane in groups]
        ssh = MagicMock()
        with patch.object(q, 'workspace'), patch.object(q, 'sample_start') as sampler, \
                patch.object(q, 'stage', return_value=(ssh, [f'{q.digest(payload[0])}  inputs.tar.gz'])), \
                patch.object(q, 'execute', side_effect=[LISTING, '', RuntimeError('checksum')]), \
                patch.object(q.queue, 'deploy') as deploy:
            with self.assertRaises(q.lease.JobFailed) as failure:
                q.parallel(MagicMock(return_value=ssh), self.receipt, self.root, self.folder,
                           groups, key, payload, pending, {}, False, False)
            self.assertEqual(str(failure.exception.__cause__), 'checksum')
            deploy.assert_not_called()
            sampler.assert_not_called()

    def test_seed_reconnect_resumes_only_verified_prefix_and_charges_both_attempts(self):
        import cloud_train
        _, key, payload = self.fixture()
        first, second = MagicMock(), MagicMock()
        connect = MagicMock(return_value=second)
        failed = first.open_sftp.return_value.__enter__.return_value
        failed.stat.side_effect = FileNotFoundError()
        failed.put.side_effect = EOFError()
        resumed = second.open_sftp.return_value.__enter__.return_value
        archive = payload[0]
        content = archive.read_bytes()
        resumed.stat.side_effect = [MagicMock(st_size=4), MagicMock(st_size=len(content))]
        budget = q.TransferBudget(self.receipt)
        prefix = q.hashlib.sha256(content[:4]).hexdigest()
        with patch.object(q, 'workspace'), patch.object(q, 'execute') as remote, \
                patch.dict(sys.modules, {'paramiko': MagicMock(SSHException=ConnectionError)}), \
                patch.object(cloud_train, 'execute', return_value=prefix + '  -') as check:
            ssh, seed = q.stage_inputs(connect, first, self.root, key, True, budget)
        self.assertIs(ssh, second)
        connect.assert_called_once_with(reconnect=True)
        check.assert_called_once_with(second, f'head -c 4 -- {seed.directory}/inputs.tar.gz | sha256sum')
        resumed.put.assert_not_called()
        resumed.open.return_value.__enter__.return_value.write.assert_called_once_with(content[4:])
        self.assertEqual(budget.reserve(0), 2 * len(content))
        self.assertIs(remote.call_args.args[0], second)
        self.assertIn(f"echo '{q.digest(archive)}  inputs.tar.gz' | sha256sum -c --quiet -",
                      remote.call_args.args[1])

    def test_failed_job_stops_its_lane_only_and_uncertainty_has_priority(self):
        with self.assertRaisesRegex(q.lease.JobFailed, 'job aa'):
            self.run_lanes({0: q.lease.JobFailed('job aa')})
        self.assertEqual(set(self.seen), {0, 1, 3})
        with self.assertRaisesRegex(EOFError, 'unknown'):
            self.run_lanes({0: q.lease.JobFailed('job aa'), 1: EOFError('unknown')})
        self.assertEqual(set(self.seen), {0, 1})

    def test_setup_failure_allows_repair_without_detached_report(self):
        with self.assertRaisesRegex(q.lease.JobFailed, 'before starting either job'):
            self.run_lanes(setup_failure=True)
        self.assertEqual(self.seen, {})

    def test_restore_requires_a_completed_prefix_per_lane(self):
        def recover(_, name, key):
            archive = MagicMock()
            if name in records:
                archive.restore.return_value = dict(step=1, complete=records[name], sha256='digest')
            else:
                archive.restore.return_value = None
            return archive

        with patch.object(q, 'QueueArchive', side_effect=recover), patch.object(q.queue, 'contents'), \
                redirect_stdout(io.StringIO()):
            for records in ({'cc': True}, {'aa': False, 'cc': True}, {'aa': False, 'cc': False}):
                with self.subTest(records=records), self.assertRaises(RuntimeError):
                    q.restore(self.groups, 'key', None, self.folder)
            records = {'aa': True, 'cc': False, 'bb': True, 'dd': True}
            pending, stored = q.restore(self.groups, 'key', None, self.folder)
        self.assertEqual([[j['name'] for _, j, _, _ in group] for group in pending], [['cc'], []])
        self.assertFalse(pending[0][0][3]['complete'])
        self.assertEqual(set(stored), set(records))

    def test_handoff_cannot_release_before_verified_terminal_pair_and_idle_ticket(self):
        previous = self.root.parent / 'previous'
        receipt = previous / 'attempt-old' / 'lease.json'
        receipt.parent.mkdir(parents=True)
        receipt.write_text('{"id": 1}')
        receipt.with_suffix('.idle').touch()
        study = job('rate', '--rate', 'scratch', '--iterations', '2')

        def restore(path):
            if status == 'missing':
                return None
            with tarfile.open(path, 'w:gz') as archive:
                archive.addfile(tarfile.TarInfo('reports/rate.log'))
                for i in range(3 if status == 'short' else 4):
                    archive.addfile(tarfile.TarInfo(f'.neural/rate/arm{i//2}/{i%2:04d}.ready.json'))
            return dict(complete=status != 'partial', sha256='bad' if status == 'corrupt' else q.digest(path))

        with patch.object(q.queue, 'wait_for_idle'), patch.object(q, 'preflight'), \
                patch.object(q.check_handoff, 'validate', return_value=4), \
                patch.object(q.queue, 'plan_inputs', return_value=([study], 'key', [])), \
                patch.object(q, 'QueueArchive') as archive, patch.object(q.lease, 'claim') as claim, \
                patch.object(q.v, 'release') as release, patch.object(q.v, 'owned') as owned, \
                redirect_stdout(io.StringIO()):
            archive.return_value.restore.side_effect = restore
            for status in ('missing', 'partial', 'corrupt', 'short', 'lost-ticket'):
                if status == 'lost-ticket':
                    receipt.with_suffix('.idle').unlink()
                with self.subTest(status=status), self.assertRaises(RuntimeError):
                    q.migrate(None, receipt, self.root, self.folder, previous, None, .85)
            claim.assert_not_called()
            release.assert_not_called()
            receipt.with_suffix('.idle').touch()
            claim.return_value = ({'id': 1}, receipt, 'host', 12)
            receipt.with_suffix('.closed').touch()
            owned.return_value = True
            with self.assertRaisesRegex(RuntimeError, 'previous worker'):
                q.migrate(None, receipt, self.root, self.folder, previous, None, .85)
            release.assert_called_once_with(None, receipt)
            owned.assert_called_once()
