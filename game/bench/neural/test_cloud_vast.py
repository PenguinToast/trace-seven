"""Isolated rental lifecycle checks. No provider, watcher process or keys."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_vast as v


class Clock:
    def __init__(self):
        self.now = 100

    def time(self):
        return self.now

    def sleep(self, seconds):
        self.now += seconds


class ProjectWatchdogTests(unittest.TestCase):
    def setUp(self):
        self.clock = Clock()
        self.enterContext(patch.object(v, 'time', self.clock))
        tmp = self.enterContext(tempfile.TemporaryDirectory())
        self.receipt = Path(tmp) / '.neural' / 'queue' / ('attempt-' + 'f' * 32) / 'lease.json'
        self.receipt.parent.mkdir(parents=True)
        self.lease = dict(id=73, label='trace7-neural-' + 'a' * 32, observed=True,
                          market='on-demand', rate=.8, hourly_limit=.8, submitted=90,
                          gpu='RTX 4090', gpus=2, deadline=700)
        self.project = self.receipt.with_suffix('.project')
        self.item = dict(id=73, label=self.lease['label'], is_bid=False, actual_status='running',
                         gpu_name='RTX 4090', num_gpus=2, cpu_ram=48000, cpu_cores_effective=32, dph_total=.8)
        v._write(self.receipt, self.lease)
        v._write(self.project, dict(lease=self.lease, until=700))
        self.api = object.__new__(v.Vast)
        self.api.http = Mock()

    def inventory(self, **change):
        result = Mock(status_code=200)
        result.json.return_value = dict(instances=[dict(self.item, **change)])
        return result

    def test_restart_waits_for_positive_health_before_renewal(self):
        import requests
        # More failures than a normal GET can absorb, then a healthy read,
        # then a definitive price change requiring immediate shutdown.
        snapshots = []
        replies = iter([requests.ConnectionError(), requests.Timeout(),
                        Mock(status_code=429, headers={'Retry-After': '35'}),
                        Mock(status_code=502, headers={}), Mock(status_code=503, headers={}),
                        self.inventory(), self.inventory(dph_total=.9)])

        def request(method, *args, **kwargs):
            snapshots.append((method, self.clock.now, v.project_deadline(self.receipt, self.lease)))
            reply = next(replies)
            if isinstance(reply, Exception):
                raise reply
            return reply

        self.api.http.request.side_effect = request
        with patch.object(v, 'release') as release:
            v.watchdog(self.api, self.receipt)
        release.assert_called_once_with(self.api, self.receipt)
        self.assertEqual([m for m, _, _ in snapshots], ['GET'] * 7)
        self.assertGreaterEqual(snapshots[3][1] - snapshots[2][1], 35)
        self.assertEqual([end for _, _, end in snapshots[:-1]], [700] * 6)
        self.assertEqual(snapshots[-1][2], snapshots[-2][1] + 360 * 60)
        self.assertLessEqual(json.loads(self.project.read_bytes())['reserved_24h'], v.DAILY_LIMIT)
        self.assertIsNone(v._watch_deadline.get())

    def test_retry_after_cannot_push_out_expiry_or_override_release(self):
        self.clock.now = 687
        self.api.http.request.return_value = Mock(status_code=429, headers={'Retry-After': '90'})
        with patch.object(v, 'release') as release, patch.object(v, 'renew') as renew:
            v.watchdog(self.api, self.receipt)
            release.assert_called_once()
            renew.assert_not_called()
        self.assertEqual(self.clock.now, 700)
        self.api.http.request.assert_called_once()
        self.assertLessEqual(sum(self.api.http.request.call_args.kwargs['timeout']), 13)

        def closing(*args, **kwargs):
            self.receipt.with_suffix('.closing').touch()
            return Mock(status_code=503, headers={})

        self.clock.now = 100
        self.api.http.request.side_effect = closing
        with patch.object(v, 'release') as release:
            v.watchdog(self.api, self.receipt)
            release.assert_called_once()
        self.assertEqual(self.clock.now, 100)

    def test_ssl_auth_and_incomplete_inventory_fail_closed(self):
        import requests
        partial = self.inventory()
        partial.json.return_value['next_token'] = 'more'
        for reply in (requests.exceptions.SSLError(), Mock(status_code=403), partial,
                      self.inventory(actual_status='offline'), self.inventory(label='renamed')):
            with self.subTest(reply=reply), patch.object(v, 'release') as release:
                self.api.http.request.side_effect = [reply]
                v.watchdog(self.api, self.receipt)
                release.assert_called_once()
                self.assertEqual(self.clock.now, 100)
                self.assertEqual(v.project_deadline(self.receipt, self.lease), 700)

    def test_late_positive_inventory_after_suspend_cannot_renew(self):
        def delayed(*args, **kwargs):
            self.clock.now = 701
            return self.inventory()

        self.api.http.request.side_effect = delayed
        with patch.object(v, 'release') as release, patch.object(v, 'renew') as renew:
            v.watchdog(self.api, self.receipt)
            renew.assert_not_called()
            release.assert_called_once()
        self.assertEqual(self.clock.now, 701)
        self.assertEqual(v.project_deadline(self.receipt, self.lease), 700)

    def test_expired_known_project_retries_release_after_submission_grace(self):
        self.clock.now = 700
        provider = Mock()
        provider.instances.side_effect = [RuntimeError('offline')] * 20 + [[self.item], [], []]
        with patch.object(v, 'renew') as renew:
            v.watchdog(provider, self.receipt)
            renew.assert_not_called()
        self.assertGreater(self.clock.now, 700 + v.SUBMISSION_GRACE)
        provider.call.assert_called_once_with('DELETE', 'instances/73', {})
        self.assertTrue(self.receipt.with_suffix('.closing').exists())
        self.assertTrue(self.receipt.with_suffix('.closed').is_file())


class ReconnectTests(unittest.TestCase):
    direct = ('8.8.8.8', 10222)
    relay = ('ssh12.vast.ai', 31234)
    pin = 'SHA256:known'

    class SSHException(Exception):
        pass

    class AuthenticationException(SSHException):
        pass

    def setUp(self):
        self.clock = self.enterContext(patch.object(v, 'time', Clock()))
        self.enterContext(patch.dict(v.os.environ, TRACE7_VAST_PROXY='0'))
        self.lease = dict(id=73, gpu='RTX 4090', rate=.21, deadline=2000)
        self.item = dict(gpu_name='RTX 4090', num_gpus=1, is_bid=True, dph_total=.21,
                         actual_status='running', public_ipaddr=self.direct[0],
                         ports={'22/tcp': [{'HostPort': str(self.direct[1])}]},
                         ssh_host=self.relay[0], ssh_port=str(self.relay[1]))
        self.api = Mock(ssh_keys={})
        self.api.instance.return_value = self.item
        self.ssh = Mock(SSHException=self.SSHException, AuthenticationException=self.AuthenticationException)
        self.ssh.RSAKey.generate.return_value = Mock(get_name=lambda: 'ssh-rsa', get_base64=lambda: 'test')
        self.enterContext(patch.dict(sys.modules, {'paramiko': self.ssh}))
        self.attempts, self.authenticated, self.clients = [], [], []
        self.ssh.SSHClient.side_effect = self.client

    def client(self):
        client = Mock()
        self.clients.append(client)

        def handshake(host, port, **options):
            self.attempts.append((host, port))
            response = next(self.responses)
            if isinstance(response, Exception):
                raise response
            # Paramiko calls the host policy before attempting user authentication.
            key = Mock(fingerprint=response)
            policy = client.set_missing_host_key_policy.call_args.args[0]
            policy.missing_host_key(client, host, key)
            self.authenticated.append((host, port))
            client.get_transport.return_value.get_remote_server_key.return_value = key

        client.connect.side_effect = handshake
        return client

    def connect(self, *responses, fingerprint=pin, reconnect=True):
        self.responses = iter(responses)
        return v.connect(self.api, self.lease, reconnect=reconnect, fingerprint=fingerprint)

    def test_no_proxy_without_prior_host_key_even_when_preferred(self):
        v.os.environ['TRACE7_VAST_PROXY'] = '1'
        self.api.relay_id = self.lease['id']
        for reconnect in (False, True):
            with self.subTest(reconnect=reconnect):
                self.attempts.clear()
                self.authenticated.clear()
                self.connect(TimeoutError(), self.pin, fingerprint=None, reconnect=reconnect)
                self.assertEqual(self.attempts, [self.direct, self.direct])
                self.assertEqual(self.authenticated, [self.direct])

    def test_key_attachment_delay_retries_the_same_route(self):
        self.connect(self.AuthenticationException(), self.pin)
        self.assertEqual(self.attempts, [self.direct, self.direct])
        self.assertEqual(self.authenticated, [self.direct])

    def test_snapshot_hint_overrides_proxy_once_and_rechecks_pin_before_authentication(self):
        v.os.environ['TRACE7_VAST_PROXY'] = '1'
        route = v.alternate_route(self.connect(self.pin))
        v.retry_alternate(lambda **kw: self.connect(self.pin, **kw), route)
        self.connect(self.pin)
        self.assertEqual(self.authenticated, [self.relay, self.direct, self.relay])
        with self.assertRaisesRegex(ValueError, 'host key changed'):
            v.retry_alternate(lambda **kw: self.connect('SHA256:wrong', **kw), route)
        self.connect(self.pin)
        self.assertEqual(self.attempts[-2:], [self.direct, self.relay])
        self.assertEqual(self.authenticated[-2:], [self.relay, self.relay])

    def test_direct_snapshot_fallback_uses_only_the_same_lease_pin_and_current_valid_relay(self):
        route = v.alternate_route(self.connect(self.pin, fingerprint=None, reconnect=False))
        self.assertIsNotNone(route)
        self.lease['id'] += 1
        v.retry_alternate(lambda **kw: self.connect(self.pin, **kw), route)
        self.lease['id'] -= 1
        v.retry_alternate(lambda **kw: self.connect(self.pin, fingerprint=None, **kw), route)
        v.retry_alternate(lambda **kw: self.connect('new', fingerprint='new', **kw), route)
        self.item['ssh_host'] = 'ssh.vast.ai.example'
        direct = v.retry_alternate(lambda **kw: self.connect(self.pin, **kw), route)
        self.assertIsNone(v.alternate_route(direct))
        self.assertEqual(self.authenticated, [self.direct] * 5)
        self.item['ssh_host'] = 'ssh33.vast.ai'
        v.retry_alternate(lambda **kw: self.connect(self.pin, **kw), route)
        self.assertEqual(self.authenticated[-1], ('ssh33.vast.ai', self.relay[1]))

    def test_direct_failure_switches_to_pinned_relay_and_remembers_it_for_this_lease(self):
        self.connect(TimeoutError(), self.pin)
        self.assertEqual(self.attempts, [self.direct, self.relay])
        self.clients[0].close.assert_called_once()
        self.connect(self.pin)
        self.assertEqual(self.authenticated, [self.relay, self.relay])
        self.api.call.assert_called_once()
        self.ssh.AutoAddPolicy.assert_not_called()
        self.lease['id'] += 1
        self.connect(self.pin)
        self.assertEqual(self.attempts[-1], self.direct)

    def test_changed_host_key_aborts_before_authentication_or_retry(self):
        for prefer, expected in [('0', [self.direct]), ('1', [self.relay]), ('0', [self.direct, self.relay])]:
            with self.subTest(expected=expected):
                v.os.environ['TRACE7_VAST_PROXY'] = prefer
                self.attempts.clear()
                failures = [TimeoutError()] if len(expected) == 2 else []
                with self.assertRaisesRegex(ValueError, 'host key changed'):
                    self.connect(*failures, 'SHA256:changed', self.pin)
                self.assertEqual(self.attempts, expected)
                self.clients[-1].close.assert_called_once()
                self.assertFalse(self.authenticated)

    def test_invalid_direct_endpoint_aborts_even_with_a_pinned_relay(self):
        v.os.environ['TRACE7_VAST_PROXY'] = '1'
        for host, port in [('127.0.0.1', 22), ('10.0.0.1', 22), (self.direct[0], 65536)]:
            with self.subTest(host=host, port=port):
                self.item.update(public_ipaddr=host, ports={'22/tcp': [{'HostPort': str(port)}]})
                with self.assertRaisesRegex(ValueError, 'public direct SSH'):
                    self.connect(self.pin)
                self.assertFalse(self.attempts)

    def test_invalid_relay_never_receives_a_connection(self):
        v.os.environ['TRACE7_VAST_PROXY'] = '1'
        for host, port in [('ssh12.vast.ai.example', 22), ('localhost', 22), ('10.0.0.1', 22),
                           ('ssh.vast.ai', 0), ('ssh1.vast.ai', 65536), ('ssh.vast.ai', '22\n')]:
            with self.subTest(host=host, port=port):
                self.item.update(ssh_host=host, ssh_port=port)
                self.attempts.clear()
                self.connect(TimeoutError(), self.pin)
                self.assertEqual(self.attempts, [self.direct, self.direct])

    def test_retry_window_during_renewal_distinguishes_authentication_from_disconnect(self):
        self.lease['deadline'] = self.clock.time() - 1
        with patch.object(v, 'project_deadline', return_value=2000):
            with self.assertRaises(v.SSHUnavailable):
                self.connect(*(TimeoutError() for _ in range(21)))
            with self.assertRaises(RuntimeError) as caught:
                self.connect(*(self.AuthenticationException() for _ in range(21)))
            self.assertNotIsInstance(caught.exception, v.SSHUnavailable)

    def test_switching_endpoints_shares_one_reconnect_deadline(self):
        start = self.clock.time()
        with self.assertRaisesRegex(v.SSHUnavailable, 'setup window: SSH'):
            self.connect(*(self.SSHException() for _ in range(21)))
        self.assertEqual(self.clock.time() - start, 300)
        self.assertEqual(self.attempts, [self.direct, self.relay] * 10)
        self.assertFalse(self.authenticated)
        for client in self.clients:
            client.close.assert_called_once()


class RentalTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / '.neural'
        self.folder = self.attempt('run-a')
        self.receipt = self.folder / 'lease.json'
        self.clock = Clock()
        self.api = Mock()
        self.api.instances.return_value = []
        self.api.rent.return_value = 73
        self.offer = dict(id=7, gpu_name='RTX 4090', min_bid=.2, dph_total=.21,
                          storage_total_cost=.01, inet_up_cost=.01, inet_down_cost=.01)
        self.api.offers.return_value = [self.offer]

        def started(*args, **kwargs):
            self.receipt.with_suffix('.ready').touch()
            return Mock(poll=Mock(return_value=None))

        timer = patch.object(v, 'time', self.clock)
        watcher = patch.object(v.subprocess, 'Popen', side_effect=started)
        timer.start()
        self.addCleanup(timer.stop)
        self.watcher = watcher.start()
        self.addCleanup(watcher.stop)

    def attempt(self, run):
        path = self.root / run / ('attempt-' + 'b' * 32)
        path.mkdir(parents=True)
        return path

    def launch(self, **kwargs):
        return v.launch(self.api, self.folder, [], 24, 'image', 30, .3, **kwargs)[0]

    def test_lost_put_acknowledgement_is_pinned_and_deleted_when_it_eventually_appears(self):
        self.api.rent.side_effect = TimeoutError()
        with self.assertRaisesRegex(RuntimeError, 'Check Vast'):
            self.launch()
        self.assertFalse(self.receipt.with_suffix('.closed').exists())
        lease = json.loads(self.receipt.read_bytes())
        self.assertNotIn('id', lease)
        with self.assertRaisesRegex(RuntimeError, 'existing local rental'):
            v.launch(self.api, self.attempt('run-b'), [], 24, 'image', 30, .3)
        self.api.rent.assert_called_once()
        item = dict(id=99, label=lease['label'])
        self.api.instances.side_effect = [[], [], [item], [], []]

        def remove(method, path, data):
            self.assertEqual(json.loads(self.receipt.read_bytes())['id'], 99)

        self.api.call.side_effect = remove
        v.watchdog(self.api, self.receipt)
        self.api.call.assert_called_once_with('DELETE', 'instances/99', {})
        self.assertTrue(self.receipt.with_suffix('.closed').exists())

    def test_legacy_receipt_and_active_reservation_each_block_another_experiment(self):
        prior = self.attempt('legacy') / 'lease.json'
        prior.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'existing local rental'):
            self.launch()
        self.assertEqual(prior.read_text(), '{}')
        prior.with_suffix('.closed').touch()
        (self.root / '.vast-reserve').mkdir()
        with self.assertRaises(FileExistsError):
            self.launch()
        self.watcher.assert_not_called()
        self.api.rent.assert_not_called()

    def test_renamed_contract_or_never_visible_id_is_not_absence(self):
        lease = self.launch()
        with self.assertRaisesRegex(RuntimeError, 'Check Vast'):
            v.release(self.api, self.receipt)
        self.assertFalse(self.receipt.with_suffix('.closed').exists())
        self.api.instances.return_value = [dict(id=lease['id'], label='different')]
        with self.assertRaisesRegex(RuntimeError, 'Check Vast'):
            v.release(self.api, self.receipt)
        self.assertFalse(self.receipt.with_suffix('.closed').exists())
        self.api.call.assert_not_called()

    def test_confirmed_rejection_still_checks_inventory(self):
        self.api.rent.side_effect = v.Rejected()
        with self.assertRaises(v.Rejected):
            self.launch()
        self.assertGreaterEqual(self.api.instances.call_count, 7)
        self.api.call.assert_not_called()
        self.assertTrue(self.receipt.with_suffix('.closed').exists())

    def test_skip_recent_rejections_across_experiments_only_in_same_market(self):
        self.api.offers.return_value = [dict(self.offer, id=i) for i in range(7, 11)]
        for i, extra in [(7, {}), (8, dict(rejected=True, market='bid', submitted=10)),
                         (9, dict(rejected=True, market='on-demand')), (10, dict(id=21))]:
            receipt = self.attempt(f'cloud-{i}') / 'lease.json'
            receipt.write_text(json.dumps(dict(offer=i, **extra)))
            closed = receipt.with_suffix('.closed')
            closed.touch()
        self.clock.now = closed.stat().st_mtime
        self.assertEqual(v._recent_rejections(self.folder, 'bid'), {7, 8})
        self.assertEqual(self.launch()['offer'], 9)
        self.clock.sleep(901)
        self.assertEqual(v._recent_rejections(self.folder, 'bid'), set())

    def test_worker_expired_before_submission_is_never_rented(self):
        self.api.instances.side_effect = lambda: self.clock.sleep(1800) or []
        with self.assertRaisesRegex(RuntimeError, 'watchdog coverage'):
            self.launch()
        self.api.rent.assert_not_called()
        self.assertTrue(self.receipt.with_suffix('.closed').exists())

    def test_ssh_timeout_excludes_machine_across_offers_for_one_day(self):
        prior = self.attempt('first') / 'lease.json'
        marker = prior.with_suffix('.stalled')
        lease = dict(id=73, machine=202, gpu='RTX 4090', rate=.21, deadline=120)
        self.api.instance.return_value = dict(gpu_name=lease['gpu'], num_gpus=1,
                                               is_bid=True, dph_total=.21, actual_status='running')
        ssh = Mock()
        key = ssh.RSAKey.generate.return_value
        key.get_name.return_value = 'ssh-rsa'
        key.get_base64.return_value = 'test'
        with patch.dict(sys.modules, {'paramiko': ssh}):
            with self.assertRaisesRegex(RuntimeError, 'No direct SSH'):
                v.connect(self.api, lease, prior)
            self.assertFalse(marker.exists())
            with self.assertRaisesRegex(RuntimeError, 'No direct SSH'):
                v.connect(self.api, dict(lease, deadline=2000), prior)
        self.assertEqual(marker.read_text(), '202')
        self.clock.now = marker.stat().st_mtime
        self.api.offers.return_value = [dict(self.offer, id=8, machine_id=202),
                                        dict(self.offer, id=9, machine_id=203)]
        self.assertEqual(self.launch()['offer'], 9)
        self.receipt.with_suffix('.closed').touch()
        self.clock.sleep(86401)
        self.folder = self.attempt('third')
        self.receipt = self.folder / 'lease.json'
        self.assertEqual(self.launch()['offer'], 8)

    def test_cold_image_waits_for_running_then_has_a_separate_ssh_budget(self):
        lease = dict(id=73, machine=202, gpu='RTX 4090', rate=.21, deadline=8000)
        ssh = Mock()
        ssh.RSAKey.generate.return_value = Mock(get_name=lambda: 'ssh-rsa', get_base64=lambda: 'test')
        row = dict(gpu_name=lease['gpu'], num_gpus=1, is_bid=True, dph_total=.21,
                   actual_status='loading', status_msg='same large layer')
        with patch.dict(sys.modules, {'paramiko': ssh}):
            for delay, status, reconnect, seconds, reason in [
                (0, 'loading', False, 3600, 'image load'),
                (3585, 'running', False, 3885, 'SSH'),
                (0, 'offline', False, 600, 'offline'),
                (0, 'loading', True, 300, 'SSH'),
            ]:
                with self.subTest(status=status, reconnect=reconnect):
                    self.clock.now = 100
                    self.api.instance.side_effect = lambda _: (
                        row if self.clock.time() < 100 + delay else dict(row, actual_status=status))
                    with self.assertRaisesRegex(RuntimeError, 'setup window: ' + reason):
                        v.connect(self.api, lease, reconnect=reconnect)
                    self.assertEqual(self.clock.time() - 100, seconds)

    def test_higher_cushion_includes_storage_in_ceiling_and_rechecks_contract(self):
        with self.assertRaisesRegex(RuntimeError, 'ceiling'):
            self.launch(cushion=.0901)
        self.api.rent.assert_not_called()
        lease = self.launch(cushion=.01)
        self.assertEqual(lease['hourly_limit'], .22)
        self.assertEqual(self.api.rent.call_args.kwargs, dict(cushion=.01, market='bid'))
        initial = dict(id=73, label=lease['label'], gpu_name=lease['gpu'], num_gpus=1,
                       is_bid=True, dph_total=.22)
        increased = dict(initial, dph_total=.2201)
        self.api.instances.side_effect = [[initial], [increased], [increased], [], []]
        v.watchdog(self.api, self.receipt)
        self.assertLess(self.clock.time(), lease['deadline'])
        self.api.call.assert_called_once_with('DELETE', 'instances/73', {})

    def test_on_demand_has_no_price_and_must_match_actual_market(self):
        del self.offer['min_bid']
        lease = self.launch(market='on-demand')
        self.assertEqual(self.api.offers.call_args.kwargs['market'], 'on-demand')
        item = dict(gpu_name='RTX 4090', num_gpus=1, is_bid=False, dph_total=.21)
        v._check_terms(dict(item, dph_total=.210000000001), lease)
        for changes in (dict(is_bid=True), dict(dph_total=.212), dict(dph_total=float('nan'))):
            with self.assertRaises(RuntimeError):
                v._check_terms(dict(item, **changes), lease)

        api = object.__new__(v.Vast)
        api.call = Mock(return_value=dict(new_contract=10))
        api.rent(self.offer, 24, 'image', 'label', market='on-demand')
        self.assertNotIn('price', api.call.call_args.args[2])
        api.rent(dict(self.offer, min_bid=.2), 24, 'image', 'label', cushion=.01)
        self.assertEqual(api.call.call_args.args[2]['price'], .21)

    def test_ambiguous_http_errors_are_not_confirmed_rejections(self):
        api = object.__new__(v.Vast)
        api.http = Mock()
        response = api.http.request.return_value
        for status in (408, 409, 429, 503):
            response.status_code = status
            with self.assertRaises(RuntimeError) as caught:
                api.call('PUT', 'asks/7')

            self.assertNotIsInstance(caught.exception, v.Rejected)
        for status in (400, 404, 410, 200):
            response.status_code = status
            response.json.return_value = dict(success=False)
            with self.assertRaises(v.Rejected):
                api.call('PUT', 'asks/7')

    def test_throttled_read_retries_without_resubmitting_rental(self):
        api = object.__new__(v.Vast)
        api.http = Mock()
        lease = dict(id=73, label='trace7-neural-' + 'e'*32)
        busy = Mock(status_code=429, headers={'Retry-After': '20'})
        success = Mock(status_code=200)
        success.json.return_value = dict(instances=lease)
        api.http.request.side_effect = [busy, success, busy]
        before = self.clock.time()
        self.assertEqual(api.instance(lease), lease)
        self.assertEqual(self.clock.time() - before, 20)
        with self.assertRaises(RuntimeError):
            api.call('PUT', 'asks/7')
        self.assertEqual(api.http.request.call_count, 3)

    def test_throttled_ssh_key_attachment_reuses_the_same_public_key(self):
        api = object.__new__(v.Vast)
        api.http = Mock()
        busy = Mock(status_code=429, headers={'Retry-After': '28'})
        success = Mock(status_code=200)
        success.json.return_value = dict(success=True)
        api.http.request.side_effect = [busy, success]
        before = self.clock.time()
        api.call('POST', 'instances/73/ssh', dict(ssh_key='test-public'))
        self.assertEqual(self.clock.time() - before, 28)
        calls = api.http.request.call_args_list
        self.assertEqual(calls[0], calls[1])
