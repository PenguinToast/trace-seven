"""Local-only job/lease boundary tests with a fake SSH worker."""
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import MagicMock, Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_lease as lease
import cloud_train as trainer
import cloud_vast as v


class Recovery(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / '.neural' / 'queue'
        self.folder = self.root / ('attempt-' + 'a'*32)
        self.folder.mkdir(parents=True)
        self.receipt = self.folder / 'lease.json'
        self.guard = self.receipt.with_suffix('.watch').open('a+b')
        self.addCleanup(self.guard.close)
        self.assertTrue(v._lock_watch(self.guard))
        self.receipt.with_suffix('.ready').touch()
        self.marker = self.receipt.with_suffix('.repair')
        self.record = dict(id=77, label='trace7-neural-' + 'f'*32, observed=True, deadline=time.time()+7200,
                           gpu='RTX 4090', market='on-demand', rate=.45, reserved_24h=8)
        self.receipt.write_text(json.dumps(self.record))
        self.vast = Mock()
        self.item = dict(id=77, label=self.record['label'], actual_status='running', num_gpus=1,
                         gpu_name='RTX 4090', dph_total=.45, is_bid=False)
        self.vast.instances.return_value = [self.item]
        self.ssh = Mock()
        self.ssh.get_transport.return_value.get_remote_server_key.return_value.fingerprint = 'pinned'
        self.ssh.__enter__ = Mock(return_value=self.ssh)
        self.ssh.__exit__ = Mock(return_value=False)
        for module, name, value in [
                (v, 'launch', (self.record, self.receipt, dict(cpu_cores_effective=10))),
                (v, 'release', None), (v, 'connect', self.ssh), (trainer, 'execute', 'device')]:
            p = patch.object(module, name, return_value=value)
            setattr(self, name, p.start())
            self.addCleanup(p.stop)

    def run_job(self, failure=None, *, reuse=None, scope='plan'):
        folder = self.folder if not reuse else self.root / 'attempt-next'
        folder.mkdir(exist_ok=True)
        with lease.session(self.vast, folder, [], 32, 'image', 120, .5, 'on-demand',
                           scope, reuse=reuse) as (connect, workers):
            self.assertEqual(workers, 8)
            connect()
            if failure:
                raise failure

    def crash(self):
        with self.assertRaises(lease.JobFailed):
            self.run_job(lease.JobFailed('trainer exit 1'))
        self.assertTrue(self.marker.exists())
        self.release.assert_not_called()

    def test_one_claim_under_original_watchdog_then_release(self):
        self.crash()
        original = self.receipt.read_bytes()
        self.run_job(reuse=self.receipt)
        self.assertEqual(self.receipt.read_bytes(), original)
        self.assertFalse(self.marker.exists())
        with self.assertRaises(FileNotFoundError):
            self.run_job(reuse=self.receipt)
        self.launch.assert_called_once()
        self.release.assert_called_once_with(self.vast, self.receipt)

    def test_watchdog_pins_worker_before_or_after_a_short_job(self):
        self.record.pop('observed')
        self.crash()
        self.assertEqual(json.loads(self.marker.read_bytes())['lease'], dict(self.record, observed=True))
        self.marker.unlink()
        self.receipt.write_text(json.dumps(self.record))
        self.crash()
        self.run_job(reuse=self.receipt)
        self.assertTrue(json.loads(self.receipt.read_bytes())['observed'])

    def test_foreign_plan_expiry_and_renamed_contract_cannot_claim_or_release(self):
        self.crash()
        with self.assertRaises(ValueError):
            self.run_job(reuse=self.receipt, scope='other')
        with patch.object(lease.time, 'time', return_value=self.record['deadline']):
            with self.assertRaises(RuntimeError):
                self.run_job(reuse=self.receipt)
        self.item['label'] = 'another-project'
        with self.assertRaises(RuntimeError):
            self.run_job(reuse=self.receipt)
        self.assertTrue(self.marker.exists())
        self.release.assert_not_called()
        self.launch.assert_called_once()

    def test_changed_host_or_ambiguous_exit_does_not_replay_job(self):
        self.crash()
        self.ssh.get_transport.return_value.get_remote_server_key.return_value.fingerprint = 'other'
        with self.assertRaisesRegex(RuntimeError, 'host key'):
            self.run_job(reuse=self.receipt)
        self.release.assert_called_once()
        self.assertFalse(self.marker.exists())
        with self.assertRaises(EOFError):
            self.run_job(EOFError())
        self.assertFalse(self.marker.exists())

    def test_unhealthy_worker_is_released_after_job_exit(self):
        self.item['actual_status'] = 'offline'
        with self.assertRaisesRegex(RuntimeError, 'no longer running'):
            self.run_job(lease.JobFailed('exit 1'))
        self.assertFalse(self.marker.exists())
        self.release.assert_called_once()

    def test_stale_watchdog_marker_cannot_retain_a_billed_worker(self):
        self.guard.close()
        self.assertFalse(v.watching(self.receipt))
        with self.assertRaises(lease.JobFailed):
            self.run_job(lease.JobFailed('exit 1'))
        self.assertFalse(self.marker.exists())
        self.release.assert_called_once()

    def test_abandoned_watchdog_cannot_authorize_resume(self):
        self.crash()
        self.guard.close()
        with self.assertRaisesRegex(RuntimeError, 'unavailable'):
            self.run_job(reuse=self.receipt)
        self.assertTrue(self.marker.exists())
        self.launch.assert_called_once()

    def test_failed_diagnostics_keep_a_confirmed_exit_but_never_infer_one(self):
        client = MagicMock()
        callback = Mock(side_effect=OSError('diagnostics unavailable'))
        with patch.dict(sys.modules, paramiko=Mock(SSHException=ConnectionError)), \
                patch.object(trainer, 'status', return_value=101) as status:
            with self.assertRaisesRegex(lease.JobFailed, '101'):
                trainer.monitor(Mock(return_value=client), client, '/tmp/run', 'reports/one', callback)
            self.assertEqual(callback.call_count, 4)
            status.assert_called_once()
            status.side_effect = EOFError
            with self.assertRaises(EOFError):
                trainer.monitor(Mock(return_value=client), client, '/tmp/run', 'reports/one', callback)

    def test_health_probe_reconnects_after_diagnostics_and_requires_a_gpu(self):
        self.ssh.get_transport.return_value.is_active.return_value = False
        self.execute.return_value = ''
        with self.assertRaisesRegex(RuntimeError, 'No GPU'):
            self.run_job(lease.JobFailed('exit 1'))
        self.assertEqual(self.connect.call_count, 2)
        self.assertTrue(self.connect.call_args.kwargs['reconnect'])
        self.assertFalse(self.marker.exists())
        self.release.assert_called_once()

    def test_active_transport_with_a_dead_channel_does_not_cost_the_worker(self):
        self.ssh.get_transport.return_value.is_active.return_value = True
        self.execute.side_effect = [EOFError(), 'GPU-1']
        self.crash()
        self.assertEqual(self.execute.call_count, 2)
        self.assertEqual(self.connect.call_count, 2)
        self.assertEqual(self.connect.call_args.kwargs['fingerprint'], 'pinned')
        self.assertTrue(self.connect.call_args.kwargs['reconnect'])

    def project(self):
        v.keep_worker(self.receipt, self.record)
        v._write(self.receipt.with_suffix('.idle'), lease.ticket(self.record, None, 'pinned', 8))
        return self.receipt.with_suffix('.interrupted')

    def stream_predecessor(self):
        self.project()
        self.idle = self.receipt.with_suffix('.idle')
        self.stream = self.receipt.with_suffix('.stream')
        self.campaign = sha256(b'campaign plan').hexdigest()
        self.prior = self.root / ('attempt-' + 'b' * 32) / 'claimed.json'
        self.prior.parent.mkdir()
        # The controller already owned this ticket before holds were introduced.
        self.idle.rename(self.prior)
        self.next = self.root / ('attempt-' + 'c' * 32)
        self.next.mkdir()

    def test_stream_hold_precedes_backup_handoff_and_survives_identical_restart(self):
        self.stream_predecessor()
        project = self.receipt.with_suffix('.project')
        grant = project.read_bytes()
        token = lease.hold_stream(self.receipt, self.campaign, 'pinned', self.prior)
        original = self.stream.read_bytes()
        lease.check_stream(self.receipt, token)
        with self.assertRaisesRegex(RuntimeError, 'handoff'):
            lease.unhold_stream(self.receipt, token, drained=True)
        self.idle.write_bytes(self.prior.read_bytes())
        self.assertEqual(lease.hold_stream(self.receipt, self.campaign, 'pinned', self.prior), token)
        with self.assertRaises(RuntimeError):
            lease.hold_stream(self.receipt, '1' * 64, 'pinned', self.prior)
        with self.assertRaises(ValueError):
            lease.hold_stream(self.receipt, self.campaign, 'other', self.prior)
        with self.assertRaises(RuntimeError):
            lease.unhold_stream(self.receipt, dict(token, campaign='2' * 64), drained=True)
        with self.assertRaises(RuntimeError):
            lease.unhold_stream(self.receipt, token, drained=False)
        with self.assertRaisesRegex(RuntimeError, 'stream campaign'):
            lease.claim(self.vast, self.root, self.receipt, 'next', self.next)
        self.assertEqual(self.stream.read_bytes(), original)
        self.assertFalse((self.next / 'claimed.json').exists())
        self.vast.instances.assert_not_called()
        lease.unhold_stream(self.receipt, token, drained=True)
        self.assertFalse(self.stream.exists())
        self.assertEqual(self.idle.read_bytes(), self.prior.read_bytes())
        self.assertEqual(grant, project.read_bytes())
        self.release.assert_not_called()
        lease.claim(self.vast, self.root, self.receipt, 'next', self.next)
        self.assertFalse(self.idle.exists())

    def test_interrupted_ticket_cannot_be_followed_until_stream_drains(self):
        self.stream_predecessor()
        interrupted = self.receipt.with_suffix('.interrupted')
        token = lease.hold_stream(self.receipt, self.campaign, 'pinned', self.prior)
        scope = {'dual': '8' * 64}
        record = dict(lease.ticket(self.record, scope, 'pinned', 8), experiment=self.root.name)
        for change in (dict(experiment='other'), dict(host='other'), dict(scope=None),
                       dict(lease=dict(self.record, id=88))):
            v._write(interrupted, dict(record, **change))
            with self.assertRaises(ValueError):
                lease.unhold_stream(self.receipt, token, drained=True)
        v._write(interrupted, record)
        with self.assertRaisesRegex(RuntimeError, 'stream campaign'):
            lease.claim(self.vast, self.root, self.receipt, scope, self.next, follow=True)
        lease.unhold_stream(self.receipt, token, drained=True)
        with self.assertRaisesRegex(RuntimeError, 'Inspect the detached'):
            lease.claim(self.vast, self.root, self.receipt, scope, self.next)
        lease.claim(self.vast, self.root, self.receipt, scope, self.next, follow=True)
        self.assertEqual(json.loads((self.next / 'claimed.json').read_bytes()), record)

    def test_stream_claim_after_remote_inspection_still_fences_ordinary_waiter(self):
        self.stream_predecessor()
        self.idle.write_bytes(self.prior.read_bytes())

        def check(*args):
            lease.hold_stream(self.receipt, self.campaign, 'pinned', self.prior)
            return self.record

        with patch.object(lease, 'check', check), self.assertRaisesRegex(RuntimeError, 'stream campaign'):
            lease.claim(self.vast, self.root, self.receipt, 'next', self.next)
        self.assertTrue(self.idle.exists() and self.stream.exists())
        self.assertFalse((self.next / 'claimed.json').exists())
        self.release.assert_not_called()

    def test_newer_claim_fences_a_stale_stream_owner_even_with_identical_ticket_bytes(self):
        self.stream_predecessor()
        self.idle.write_bytes(self.prior.read_bytes())
        lease.claim(self.vast, self.root, self.receipt, 'next', self.next)
        self.idle.write_bytes(self.prior.read_bytes())
        with self.assertRaisesRegex(RuntimeError, 'newer controller'):
            lease.hold_stream(self.receipt, self.campaign, 'pinned', self.prior)
        self.assertFalse(self.stream.exists())
        token = lease.hold_stream(self.receipt, self.campaign, 'pinned', self.next / 'claimed.json')
        lease.check_stream(self.receipt, token)

    def test_stream_cannot_bypass_competing_claim_lock_or_expired_supervision(self):
        self.stream_predecessor()
        self.idle.write_bytes(self.prior.read_bytes())
        with lease._claim_lock(self.receipt):
            with self.assertRaisesRegex(RuntimeError, 'claim in progress'):
                lease.hold_stream(self.receipt, self.campaign, 'pinned', self.prior)
            with self.assertRaisesRegex(RuntimeError, 'claim in progress'):
                lease.claim(self.vast, self.root, self.receipt, 'next', self.next)
        token = lease.hold_stream(self.receipt, self.campaign, 'pinned', self.prior)
        with patch.object(lease.time, 'time', return_value=self.record['deadline']):
            with self.assertRaisesRegex(RuntimeError, 'supervised'):
                lease.check_stream(self.receipt, token)
        self.guard.close()
        with self.assertRaisesRegex(RuntimeError, 'supervised'):
            lease.unhold_stream(self.receipt, token, drained=True)
        self.assertTrue(self.stream.exists() and self.idle.exists())
        self.release.assert_not_called()

    def test_lost_first_connection_after_claim_only_allows_inspection_of_same_scope(self):
        interrupted = self.project()
        grant = self.receipt.with_suffix('.project').read_bytes()
        scope = dict(dual='expected')
        self.connect.side_effect = v.SSHUnavailable('setup timed out')
        folder = self.root / 'review'
        folder.mkdir()
        with self.assertRaises(lease.JobFailed), lease.session(
                self.vast, folder, [], 32, 'image', 120, 0., 'on-demand', scope, reuse=self.receipt) as (connect, _):
            try:
                connect()
            except Exception as err:
                raise lease.JobFailed('setup') from err
        self.assertTrue((folder / 'claimed.json').exists())
        self.assertEqual(json.loads(interrupted.read_bytes()), dict(
            lease=self.record, scope=scope, host='pinned', workers=8, experiment=self.root.name))
        self.assertEqual(self.receipt.with_suffix('.project').read_bytes(), grant)
        self.assertFalse(self.marker.exists() or self.receipt.with_suffix('.idle').exists())
        with self.assertRaisesRegex(RuntimeError, 'Inspect the detached'):
            self.run_job(reuse=self.receipt, scope=scope)
        with self.assertRaisesRegex(ValueError, 'does not match'):
            lease.claim(self.vast, self.root, self.receipt, 'wrong', folder, follow=True)
        self.connect.side_effect = None
        follow = self.root / 'inspection'
        follow.mkdir()
        with lease.session(self.vast, follow, [], 32, 'image', 120, 0., 'on-demand',
                           scope, reuse=self.receipt, follow=True) as (connect, _):
            connect()
        self.assertFalse(interrupted.exists())
        self.assertTrue(self.receipt.with_suffix('.idle').exists())
        self.assertEqual(self.connect.call_args.kwargs['fingerprint'], 'pinned')
        self.launch.assert_not_called()
        self.release.assert_not_called()

    def test_lost_connection_during_valid_renewal_uses_authorized_deadline(self):
        interrupted = self.project()
        original = self.record['deadline']
        grant = self.receipt.with_suffix('.project')
        v._write(grant, dict(lease=self.record, until=original + 3600))
        self.connect.side_effect = v.SSHUnavailable('setup timed out')
        with patch.object(lease.time, 'time', return_value=original+10), self.assertRaises(v.SSHUnavailable):
            self.run_job(reuse=self.receipt)
        self.assertTrue(interrupted.exists())
        self.release.assert_not_called()

    def test_lost_health_probe_never_grants_clean_handoff_or_repair(self):
        interrupted = self.project()
        self.execute.side_effect = [EOFError(), ConnectionResetError()]
        with self.assertRaises(ConnectionResetError):
            self.run_job(reuse=self.receipt)
        self.assertEqual(self.connect.call_count, 2)
        self.assertTrue(interrupted.exists())
        self.assertFalse(self.marker.exists() or self.receipt.with_suffix('.idle').exists())
        self.release.assert_not_called()

    def test_lost_retry_after_known_exit_still_requires_inspection(self):
        interrupted = self.project()
        self.execute.side_effect = EOFError()
        self.connect.side_effect = [self.ssh, TimeoutError('reconnect')]
        with self.assertRaisesRegex(TimeoutError, 'reconnect'):
            self.run_job(lease.JobFailed('exit 1'), reuse=self.receipt)
        self.assertTrue(interrupted.exists())
        self.assertFalse(self.marker.exists())
        self.release.assert_not_called()

    def test_missing_watchdog_during_connect_prevents_retention(self):
        interrupted = self.project()
        def lose_guard(*args, **kwargs):
            self.guard.close()
            raise EOFError()
        self.connect.side_effect = lose_guard
        with self.assertRaises(EOFError):
            self.run_job(reuse=self.receipt)
        self.assertFalse(interrupted.exists())
        self.release.assert_called_once()

    def test_outage_on_dual_worker_rechecks_gpu_contract_before_the_budget(self):
        self.item.update(num_gpus=2, cpu_cores_effective=32, cpu_ram=48000)
        self.record.update(gpus=2, hourly_limit=.451)
        v._write(self.receipt, self.record)
        interrupted = self.project()

        def lose_terms(*args, **kwargs):
            self.item['num_gpus'] = 1
            raise ConnectionResetError()

        self.connect.side_effect = lose_terms
        folder = self.root / 'review'
        folder.mkdir()
        with self.assertRaisesRegex(RuntimeError, 'rental terms'), lease.session(
                self.vast, folder, [], 32, 'image', 120, 0., 'on-demand', dict(dual='key'),
                reuse=self.receipt, gpus=2) as (connect, _):
            connect()
        self.assertFalse(interrupted.exists())
        self.release.assert_called_once()

    def test_transport_exception_rechecks_spending(self):
        interrupted = self.project()
        previous = self.root / ('attempt-' + 'b'*32) / 'lease.json'
        previous.parent.mkdir()
        v._write(previous, dict(self.record, id=100, submitted=time.time()-23*3600, rate=1.25))
        self.connect.side_effect = EOFError()
        with self.assertRaisesRegex(RuntimeError, 'daily budget'):
            self.run_job(reuse=self.receipt)
        self.assertFalse(interrupted.exists())
        self.release.assert_called_once()

    def test_unpinned_setup_and_nontransport_errors_do_not_retain(self):
        v.keep_worker(self.receipt, self.record)
        interrupted = self.receipt.with_suffix('.interrupted')
        for error in (EOFError(), PermissionError('auth'), ValueError('host key changed'),
                      OSError('disk error'), RuntimeError('Instance unavailable')):
            self.connect.side_effect = error
            with self.subTest(error=str(error)), self.assertRaises(type(error)):
                with lease.manage(self.vast, self.folder, self.record, self.receipt, 'plan',
                                  None if isinstance(error, EOFError) else 'pinned', 8) as (connect, _):
                    connect()
            self.assertFalse(interrupted.exists())
            self.release.assert_called_once()
            self.release.reset_mock()

    def test_disconnect_reattaches_to_same_detached_command_before_reporting_crash(self):
        original, new = MagicMock(), MagicMock()
        for client in (original, new):
            client.get_transport.return_value.get_remote_server_key.return_value.fingerprint = 'pinned'
        original.open_sftp.side_effect = EOFError
        connect = Mock(return_value=new)
        callback = Mock()
        with patch.dict(sys.modules, paramiko=Mock(SSHException=ConnectionError)), \
                patch.object(trainer, 'status', return_value=101), patch.object(trainer, 'start') as start:
            with self.assertRaisesRegex(lease.JobFailed, '101'):
                trainer.monitor(connect, original, '/tmp/run', 'reports/one', callback)
        connect.assert_called_once_with(reconnect=True)
        start.assert_not_called()
        callback.assert_called_once_with(new, new.open_sftp.return_value.__enter__.return_value, 101)

    def test_snapshot_resume_checks_prefix_and_requests_only_the_tail(self):
        path = self.root / 'partial'
        path.write_bytes(b'prefix')
        files = MagicMock()
        files.stat.return_value.st_size = 13
        src = io.BytesIO(b'prefix-suffix')
        src.prefetch = Mock()
        src.seek = Mock(wraps=src.seek)
        files.open.return_value.__enter__.return_value = src
        resume = (self.ssh, '/tmp/trace7-' + 'c'*24)
        self.execute.return_value = sha256(b'broken').hexdigest() + '  -'
        with self.assertRaisesRegex(ValueError, 'prefix changed'):
            trainer.receive(files, 'snapshot.tar.gz', path, 100, resume_from=resume)
        self.assertEqual(path.read_bytes(), b'prefix')
        files.open.assert_not_called()
        self.execute.return_value = sha256(b'prefix').hexdigest() + '  -'
        trainer.receive(files, 'snapshot.tar.gz', path, 100, resume_from=resume)
        src.seek.assert_called_once_with(6)
        self.assertEqual(path.read_bytes(), b'prefix-suffix')
        self.execute.return_value = sha256(path.read_bytes()).hexdigest() + '  -'
        trainer.receive(files, 'snapshot.tar.gz', path, 100, resume_from=resume)
        files.open.assert_called_once()

    def test_upload_reuses_only_a_matching_prefix(self):
        src = self.root / 'inputs.tar.gz'
        src.write_bytes(b'prefix-suffix')
        files = Mock()
        files.stat.side_effect = [Mock(st_size=n) for n in (6, 13, 6)]
        sink = io.BytesIO()
        sink.set_pipelined = Mock()
        files.open.return_value.__enter__ = Mock(return_value=sink)
        files.open.return_value.__exit__ = Mock(return_value=False)
        self.execute.return_value = sha256(b'prefix').hexdigest() + '  -'
        expected = trainer.digest(src) + '  inputs.tar.gz'
        self.assertEqual(trainer.upload(self.ssh, files, '/tmp/task', src, src.name), expected)
        self.assertEqual(sink.getvalue(), b'-suffix')
        files.put.assert_not_called()
        self.execute.return_value = sha256(b'broken').hexdigest() + '  -'
        self.assertEqual(trainer.upload(self.ssh, files, '/tmp/task', src, src.name), expected)
        files.put.assert_called_once_with(str(src), src.name)
