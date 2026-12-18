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
                self.assertEqual(call.kwargs, dict(ceiling=0., reuse=self.receipt, wait_idle=True, expected=root.name))
            run.reset_mock()
            run.side_effect = lambda *a, **kw: self.receipt.write_text('{"gpus":2,"id":99}')
            with self.assertRaisesRegex(RuntimeError, 'original'):
                q.sequence(roots, None, self.receipt)
            self.assertEqual(run.call_count, 1)

    def test_edited_followup_plan_rejected_before_credentials_or_wait(self):
        root = q.HERE.parents[1] / '.neural' / 'heads-test'
        with patch.object(q, 'plan', return_value=([], 'changed', [])), \
                patch.object(q.queue, 'wait_for_idle') as wait, patch.object(q, 'credentials') as auth:
            with self.assertRaisesRegex(ValueError, 'sequence'):
                q.run(root, None, ceiling=0, reuse=self.receipt, wait_idle=True, expected='original')
            wait.assert_not_called()
            auth.assert_not_called()

    def run_lanes(self, failures=None, follow=False, setup_failure=False):
        # Both first jobs must enter snapshot_job together. A serial dispatcher
        # fails the bounded barrier instead of passing on sequential mock calls.
        barrier = threading.Barrier(2, timeout=5)
        pending = [[(i, j, object(), None) for i, j in lane] for lane in self.groups]
        self.seen = {}
        self.clients = []

        def connect(**kwargs):
            client = MagicMock()
            self.clients.append(client)
            return client

        def stage(c, client, prefix, *args, **kwargs):
            if setup_failure and IDS[0] in prefix:
                raise EOFError('setup')
            return client

        def snapshot(_, client, prefix, directory, folder, i, item, archive, previous, **kw):
            self.seen[i] = (client, prefix, directory, item['name'], kw)
            if i < 2:
                barrier.wait()
            if failures and i in failures:
                raise failures[i]
            return client

        with patch.object(q, 'execute', return_value=LISTING), \
                patch.object(q, 'sample_start', side_effect=lambda c, ssh, *rest: ssh) as sampler, \
                patch.object(q, 'sample_read') as samples, \
                patch.object(q.queue, 'deploy', side_effect=stage) as deploy, \
                patch.object(q.queue, 'check_detached') as inspect, \
                patch.object(q.queue, 'snapshot_job', autospec=True, side_effect=snapshot), \
                redirect_stdout(io.StringIO()):
            q.parallel(connect, self.receipt, self.root, self.folder, self.groups, 'key', [], pending,
                       {}, follow, follow)
        self.assertTrue(samples.call_args.kwargs['finish'])
        self.assertEqual(sampler.call_args.args[3], IDS)
        self.assertEqual(sampler.call_args.args[5], [self.seen[i][4]['busy_flag'] for i in range(2)])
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
        self.assertEqual(inspect.call_count, 2)
        self.assertEqual([self.seen[i][4]['attached'] for i in range(4)], [True, True, False, False])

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
