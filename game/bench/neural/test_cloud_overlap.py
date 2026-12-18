"""Two-node handoff against a fake inventory and local temporary ledger."""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_vast as v


class Overlap(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())) / '.neural'
        self.now = 1_800_000_000
        self.enterContext(patch.object(v, 'time')).time.return_value = self.now
        self.alive = self.enterContext(patch.object(v, 'watching', return_value=True))
        self.watch = self.enterContext(patch.object(v, '_watch'))
        self.release = self.enterContext(patch.object(v, 'release'))
        self.receipt = self.folder('a') / 'lease.json'
        self.old = dict(label='trace7-neural-' + '1' * 32, id=42, machine=10, observed=True,
                        submitted=self.now - 28 * 3600, deadline=self.now - 22 * 3600,
                        gpu='RTX 4090', market='on-demand', gpus=2, rate=.85, hourly_limit=.85)
        v._write(self.receipt, self.old)
        self.grant(2)
        self.offer = dict(id=123, machine_id=11, geolocation='Sweden, SE', gpu_name='RTX 4090',
                          num_gpus=2, direct_port_count=1, cpu_cores_effective=32, cpu_ram=48000,
                          cuda_max_good=12.8, duration=86400, cpu_arch='amd64', verification='verified',
                          reliability2=.99, storage_total_cost=.01, dph_total=.76, inet_up_cost=.017,
                          inet_down_cost=.017, inet_up=270, inet_down=395)
        self.row = dict(self.offer, id=42, label=self.old['label'], actual_status='running',
                        is_bid=False, geolocation='China, CN', machine_id=10, dph_total=.85)
        self.api = object.__new__(v.Vast)
        self.api.instances = Mock(return_value=[self.row])
        self.api.call = Mock(return_value=dict(offers=[self.offer]))
        self.api.rent = Mock(return_value=66)
        self.options = dict(market='on-demand', gpus=2, overlap=self.receipt)

    def folder(self, name):
        path = self.root / ('trial-' + name) / ('attempt-' + name * 32)
        path.mkdir(parents=True, exist_ok=True)
        return path

    def grant(self, hours):
        v._write(self.receipt.with_suffix('.project'), dict(lease=self.old, until=self.now + hours * 3600))

    def launch(self, name='b', **opts):
        return v.launch(self.api, self.folder(name), [], 48, 'image', 360, .8, **(self.options | opts))

    def test_single_explicit_dual_exception_and_distinct_market(self):
        with self.assertRaisesRegex(RuntimeError, 'existing neural'):
            self.launch(overlap=None)
        with self.assertRaises(ValueError):
            self.launch(gpus=1)
        for speed in (100, 0, float('nan'), True):
            with self.assertRaises(ValueError):
                self.launch(min_upload_mbps=speed)
        invalid = [dict(machine_id=10), dict(machine_id=None), dict(geolocation='Shanghai, CN'),
                   dict(geolocation=''), dict(verification='unverified'), dict(inet_up=199),
                   dict(inet_down=199), dict(inet_up=None), dict(inet_down=float('nan'))]
        self.api.call.return_value = dict(offers=[self.offer, *[
            dict(self.offer, dph_total=.7, id=i+1, **change) for i, change in enumerate(invalid)]])
        for kwargs in (dict(offer_id=1), dict(offer_id=456), dict(min_upload_mbps=500)):
            with self.assertRaisesRegex(RuntimeError, 'No suitable'):
                self.launch(**kwargs)
        self.api.rent.assert_not_called()
        preflight, _ = v.select_offer(self.api, self.root, 48, 360, .8, **self.options)
        self.assertEqual(preflight, self.offer)
        lease, path, offer = self.launch(offer_id=123)
        self.assertEqual((offer, lease['overlap'], lease['machine']), (self.offer, 42, 11))
        self.watch.assert_called_once()
        self.assertEqual(self.watch.call_args.args[3], path)
        self.assertEqual(json.loads(self.receipt.read_bytes()), self.old)
        self.assertFalse(self.receipt.with_suffix('.closing').exists())
        self.release.assert_not_called()
        v._check_terms(dict(offer, is_bid=False), lease)
        with self.assertRaisesRegex(RuntimeError, 'terms'):
            v._check_terms(dict(offer, is_bid=False, machine_id=10), lease)
        # A second local reservation is blocked even before inventory updates.
        with self.assertRaisesRegex(RuntimeError, 'local rental'):
            self.launch('c')
        self.api.rent.assert_called_once()

    def test_exact_healthy_predecessor_only_and_recheck_after_new_watch(self):
        invalid = [dict(id=43), dict(label='other'), dict(machine_id=55), dict(actual_status='stopped'),
                   dict(cpu_ram=10), dict(is_bid=True), dict(num_gpus=1), dict(geolocation=None)]
        for rows in ([], [self.row, dict(self.row, id=20)], *[[dict(self.row, **d)] for d in invalid]):
            self.api.instances.return_value = rows
            with self.assertRaises(RuntimeError):
                self.launch()
        self.watch.assert_not_called()
        self.api.instances.side_effect = [[self.row], []]
        with self.assertRaisesRegex(RuntimeError, 'original project'):
            self.launch()
        self.assertTrue((self.folder('b') / 'lease.closed').exists())
        self.assertFalse(self.receipt.with_suffix('.closed').exists())
        self.api.rent.assert_not_called()
        self.release.assert_not_called()

    def test_requires_both_watchdogs_and_current_grant(self):
        self.grant(0)
        with self.assertRaisesRegex(RuntimeError, 'deadline'):
            self.launch()
        self.grant(2)
        self.alive.return_value = False
        with self.assertRaisesRegex(RuntimeError, 'supervised'):
            self.launch()
        self.alive.side_effect = lambda p: p == self.receipt
        with self.assertRaisesRegex(RuntimeError, 'supervision'):
            self.launch()
        self.watch.assert_called_once()
        self.api.rent.assert_not_called()

    def test_history_plus_both_future_terms_and_transfers_once(self):
        # Past day + old remaining + replacement + both allowances + R2.
        expected = (24 + 2) * .85 + 6 * .76 + 2 * 2.5 + 1
        lease, _, _ = self.launch()
        self.assertGreater(expected, v.DAILY_LIMIT)
        self.assertAlmostEqual(lease['reserved_24h'], expected)
        with self.assertRaisesRegex(RuntimeError, 'budget'):
            v.day_reservation(self.root, self.now, 360, .76, gpus=2)
        with self.assertRaisesRegex(RuntimeError, 'budget'):
            v.day_reservation(self.root, self.now, 840, .76, gpus=2, overlap=self.receipt)

    def test_reprice_old_grant_before_submission_including_closed_history(self):
        prior = self.folder('d') / 'lease.json'
        v._write(prior, dict(self.old, submitted=self.now - 5 * 3600, id=15))
        closed = prior.with_suffix('.closed')
        closed.touch()
        os.utime(closed, (self.now - 3600, self.now - 3600))
        initial = v.day_reservation(self.root, self.now, 360, .76, gpus=2, overlap=self.receipt)
        self.assertAlmostEqual(initial, 32.66 + 4 * .85 + 2.5)
        self.watch.side_effect = lambda *_: self.grant(6)
        with self.assertRaisesRegex(RuntimeError, 'budget'):
            self.launch()
        self.watch.assert_called_once()
        self.api.rent.assert_not_called()
        self.release.assert_not_called()


if __name__ == '__main__':
    unittest.main()
