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
        mock(d, 'execute', '18000000000')
        self.stage = mock(d, 'stage_inputs', (ssh, object()))
        self.deploy = mock(d.queue, 'deploy', ssh)
        mock(d, 'sample_start')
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
        self.assertEqual(bases(), [(middle.parent, self.key), (earlier.parent, self.key)])
        with (earlier / 'selection.json').open('ab') as out:
            out.write(b' ')
        with self.assertRaisesRegex(RuntimeError, 'Earlier input plan changed'):
            bases()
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
