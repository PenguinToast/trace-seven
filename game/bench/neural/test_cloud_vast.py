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
