"""Local project lease tests. The clock, contract inventory, SSH and jobs are fakes."""
from contextlib import redirect_stdout
import io
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import MagicMock, Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_lease as lease
import cloud_queue as queue
import cloud_train as trainer
import cloud_vast as v


class ProjectLease(unittest.TestCase):
    def setUp(self):
        self.enterContext(redirect_stdout(io.StringIO()))
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name).resolve() / '.neural'
        self.now = 1_800_000_000
        clock = Mock(time=lambda: self.now)
        clock.sleep.side_effect = AssertionError('Unexpected sleep')
        self.vast = Mock()
        self.vast.instances.return_value = []
        self.vast.offers.return_value = [dict(id=7, gpu_name='RTX 4090', cpu_cores_effective=10,
                                              dph_total=1, storage_total_cost=.01,
                                              inet_up_cost=.01, inet_down_cost=.01)]
        self.vast.rent.side_effect = self.rent
        self.ssh = MagicMock()
        self.ssh.__enter__.return_value = self.ssh
        self.ssh.get_transport().get_remote_server_key().fingerprint = 'original'
        self.release = Mock()
        self.job = Mock()
        for module, name, value in (
            (v, 'time', clock), (lease, 'time', clock), (v, '_watch', self.watch),
            (v, 'connect', Mock(return_value=self.ssh)), (v, 'release', self.release),
            (trainer, 'execute', Mock(return_value='GPU-1')), (queue, 'Vast', Mock(return_value=self.vast)),
            (queue, 'credentials', Mock(return_value=['fake'])), (queue, 'archives', Mock()),
            (queue, 'QueueArchive', Mock()), (queue, 'repair_pair', Mock(return_value={})),
            (queue, 'workspace', Mock()), (queue, 'execute', Mock(return_value='ready')),
            (queue, 'stage', Mock(return_value=(self.ssh, []))), (queue, 'snapshot_job', self.job),
        ):
            p = patch.object(module, name, value)
            p.start()
            self.addCleanup(p.stop)
        queue.archives.return_value = {'scratch': Mock()}
        queue.QueueArchive.return_value.restore.return_value = None

    def rent(self, offer, disk, image, label, **kwargs):
        self.item = dict(id=77, label=label, actual_status='running', num_gpus=1,
                         gpu_name=offer['gpu_name'], dph_total=offer['dph_total'], is_bid=False)
        self.vast.instances.return_value = [self.item]
        return self.item['id']

    def watch(self, vast, folder, cmd, receipt, record):
        self.receipt = receipt
        self.project = receipt.with_suffix('.project')
        self.idle = receipt.with_suffix('.idle')
        self.repair = receipt.with_suffix('.repair')
        self.guard = receipt.with_suffix('.watch').open('a+b')
        self.addCleanup(self.guard.close)
        self.assertTrue(v._lock_watch(self.guard))
        receipt.with_suffix('.ready').touch()

    def run_queue(self, name='first', *, reuse=False, signature=None, follow=None, wait=False):
        root = self.home / name
        root.mkdir(parents=True, exist_ok=True)
        job = dict(name='example', args=['script.py'], outputs=[])
        plan = [job], signature or name, []
        with patch.dict(sys.modules, paramiko=Mock()), patch.object(queue, 'plan_inputs', return_value=plan):
            queue.run_queue(root, self.home, None if reuse else 45, None if reuse else 1,
                            'on-demand', False, reuse=self.receipt if reuse else None,
                            until_done=not reuse, follow_job=follow, wait_idle=wait)

    def test_waiter_requires_a_clean_handoff_and_never_rents(self):
        with self.assertRaisesRegex(ValueError, 'existing project worker'):
            self.run_queue(wait=True)
        self.vast.rent.assert_not_called()
        self.run_queue()
        pending = self.idle.with_suffix('.held')
        self.idle.rename(pending)

        def finish(_):
            self.assertEqual(self.job.call_count, 1)
            self.release.assert_not_called()
            pending.rename(self.idle)

        with patch.object(queue.time, 'sleep', side_effect=finish) as poll:
            self.run_queue('next', reuse=True, wait=True)
        poll.assert_called_once()
        self.assertEqual(self.job.call_count, 2)
        self.vast.rent.assert_called_once()
        self.release.assert_not_called()

    def test_waiter_leaves_failed_or_expired_project_alone(self):
        self.run_queue()
        self.idle.rename(self.repair)
        with self.assertRaisesRegex(RuntimeError, 'previous queue'):
            self.run_queue('next', reuse=True, wait=True)
        self.assertTrue(self.repair.exists())
        self.now += 48 * 3600
        with self.assertRaisesRegex(RuntimeError, 'expired'):
            self.run_queue('next', reuse=True, wait=True)
        self.assertEqual(self.job.call_count, 1)
        self.vast.rent.assert_called_once()
        self.release.assert_not_called()

    def test_completed_project_changes_queues_after_original_deadline_without_rerenting(self):
        self.run_queue()
        original = self.receipt.read_bytes()
        record = json.loads(original)
        self.assertTrue(self.idle.exists())
        # Run a single tick of the original watchdog between queue drivers.
        with patch.object(v.time, 'sleep', side_effect=StopIteration), self.assertRaises(StopIteration):
            v._supervise(self.vast, self.receipt)
        self.assertEqual(v.project_deadline(self.receipt, record), self.now + 6 * 3600)
        self.now = record['deadline'] + 1
        self.run_queue('next', reuse=True)
        self.assertEqual(self.job.call_count, 2)
        self.assertEqual(self.receipt.read_bytes(), original)
        self.assertTrue(self.idle.exists())
        self.assertFalse(self.repair.exists())
        self.vast.rent.assert_called_once()
        self.release.assert_not_called()

    def test_failure_pins_the_new_queue_even_if_another_root_has_the_same_plan(self):
        self.run_queue()
        self.job.side_effect = lease.JobFailed('exit 1')
        with self.assertRaises(lease.JobFailed):
            self.run_queue('second', reuse=True)
        self.assertFalse(self.idle.exists())
        self.assertTrue(self.repair.exists())
        self.job.side_effect = None
        for name, signature in [('first', 'second'), ('second', 'changed')]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                self.run_queue(name, reuse=True, signature=signature)
        self.assertEqual(self.job.call_count, 2)
        self.run_queue('second', reuse=True)
        self.assertFalse(self.repair.exists())
        self.assertTrue(self.idle.exists())
        self.vast.rent.assert_called_once()
        self.release.assert_not_called()

    def test_ambiguous_failure_never_authorizes_more_work(self):
        self.run_queue()
        self.job.side_effect = EOFError()
        with self.assertRaises(EOFError):
            self.run_queue('second', reuse=True)
        interrupted = self.receipt.with_suffix('.interrupted')
        self.assertEqual(json.loads(interrupted.read_bytes())['experiment'], 'second')
        with self.assertRaisesRegex(RuntimeError, 'detached job'):
            self.run_queue('second', reuse=True)
        self.release.assert_not_called()
        self.assertFalse(self.idle.exists() or self.repair.exists())

    def test_follow_requires_the_same_detached_job_and_does_not_redeploy(self):
        self.job.side_effect = EOFError()
        with self.assertRaises(EOFError):
            self.run_queue()
        self.job.side_effect = None
        files = self.ssh.open_sftp.return_value.__enter__.return_value
        files.lstat.return_value.st_mode = 0o100600
        with self.assertRaisesRegex(ValueError, 'first incomplete'):
            self.run_queue(reuse=True, follow='wrong')
        with self.assertRaisesRegex(RuntimeError, 'Missing detached'):
            self.run_queue(reuse=True, follow='example')
        self.assertTrue(self.receipt.with_suffix('.interrupted').is_file())
        files.listdir.return_value = ['example.log']
        self.run_queue(reuse=True, follow='example')
        self.assertTrue(self.job.call_args.kwargs['attached'])
        self.assertTrue(self.idle.exists())
        queue.workspace.assert_called_once()
        self.vast.rent.assert_called_once()
        self.release.assert_not_called()

    def test_daily_budget_counts_prior_queues_and_current_runtime_before_extending(self):
        self.run_queue()
        record = json.loads(self.receipt.read_bytes())
        prior = self.home / 'previous' / ('attempt-' + 'f' * 32) / 'lease.json'
        prior.parent.mkdir(parents=True)
        v._write(prior, dict(record, id=22, submitted=self.now - 22 * 3600))
        closed = prior.with_suffix('.closed')
        closed.touch()
        os.utime(closed, (self.now, self.now))
        self.now += 30 * 60
        # 22 h previous + 0.5 h current + three transfer allowances + R2.
        # Only the one-hour extension fits, even at the originally pinned rate.
        end = v.renew(self.receipt, record, self.now)
        self.assertEqual(end, self.now + 3600)
        self.assertAlmostEqual(json.loads(self.project.read_bytes())['reserved_24h'], 28.25)
        self.now = end - 10
        original = self.project.read_bytes()
        with patch.object(v, 'DAILY_LIMIT', 28.25):
            self.assertEqual(v.renew(self.receipt, record, self.now), end)
        self.assertEqual(self.project.read_bytes(), original)

    def test_watchdog_releases_expired_contract_without_renewing_or_handing_off(self):
        self.run_queue()
        record = json.loads(self.receipt.read_bytes())
        self.now = record['deadline']
        self.assertEqual(v.renew(self.receipt, record, self.now), self.now)
        with self.assertRaises(RuntimeError):
            self.run_queue('second', reuse=True)
        self.release.assert_not_called()
        v._supervise(self.vast, self.receipt)
        self.release.assert_called_once_with(self.vast, self.receipt)
        self.job.assert_called_once()

    def test_idle_watchdog_rechecks_terms_before_renewing(self):
        self.run_queue()
        original = self.project.read_bytes()
        self.item['dph_total'] += .1
        v._supervise(self.vast, self.receipt)
        self.release.assert_called_once_with(self.vast, self.receipt)
        self.assertEqual(self.project.read_bytes(), original)

    def test_renewal_rejects_another_contracts_grant(self):
        self.run_queue()
        grant = json.loads(self.project.read_bytes())
        grant['lease']['id'] += 1
        v._write(self.project, grant)
        with self.assertRaises(ValueError):
            self.run_queue('second', reuse=True)
        self.assertTrue(self.idle.exists())
        self.release.assert_not_called()
        v._supervise(self.vast, self.receipt)
        self.release.assert_called_once_with(self.vast, self.receipt)
        self.job.assert_called_once()

    def test_release_request_prevents_renewal_and_reuse_even_during_the_initial_term(self):
        self.run_queue()
        record = json.loads(self.receipt.read_bytes())
        original = self.project.read_bytes()
        self.receipt.with_suffix('.closing').touch()
        self.assertEqual(v.renew(self.receipt, record, self.now), record['deadline'])
        self.assertEqual(self.project.read_bytes(), original)
        with self.assertRaises(RuntimeError):
            self.run_queue('second', reuse=True)
        self.release.assert_not_called()
        self.job.assert_called_once()

    def test_until_done_refuses_interruptible_launch(self):
        with self.assertRaises(ValueError):
            with lease.session(self.vast, self.home, [], 32, 'image', 60, 1, 'bid', 'test',
                               until_done=True):
                self.fail('Bid launch was allowed')
        self.vast.rent.assert_not_called()
