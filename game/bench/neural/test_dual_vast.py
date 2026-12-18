"""No provider, real rental, SSH worker or watchdog process."""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_vast as v


class DualContract(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())) / '.neural'
        self.folder = self.root / 'dual' / ('attempt-' + 'a' * 32)
        self.folder.mkdir(parents=True)
        self.api = object.__new__(v.Vast)
        self.offer = dict(id=6, gpu_name='RTX 4090', num_gpus=2, direct_port_count=1,
                          cpu_cores_effective=32, cpu_ram=48000, cuda_max_good=12.8, duration=86400,
                          cpu_arch='amd64', verification='verified', reliability2=.99,
                          storage_total_cost=.01, dph_total=.724444, inet_up_cost=.017, inet_down_cost=.017)
        self.api.call = Mock(return_value=dict(offers=[self.offer]))
        self.api.instances = Mock(return_value=[])
        self.api.rent = Mock(return_value=77)
        self.clock = self.enterContext(patch.object(v, 'time'))
        self.now = 1_800_000_000
        self.clock.time.return_value = self.now
        self.watch = self.enterContext(patch.object(v, '_watch'))

    def launch(self, ceiling=.8):
        return v.launch(self.api, self.folder, [], 48, 'image', 360, ceiling, market='on-demand', gpus=2)

    def select(self):
        return v.select_offer(self.api, self.root, 48, 360, .8, market='on-demand', gpus=2)

    def test_preflight_and_launch_choose_cheapest_after_project_exclusions(self):
        prior = self.root / 'previous' / 'attempt-old' / 'lease.json'
        prior.parent.mkdir(parents=True)
        v._write(prior, dict(offer=3, market='on-demand', rejected=True, submitted=self.now - 60))
        prior.with_suffix('.closed').touch()
        prior.with_suffix('.stalled').write_text('22')
        for marker in (prior.with_suffix('.closed'), prior.with_suffix('.stalled')):
            os.utime(marker, (self.now, self.now))
        rejected = dict(self.offer, id=3, dph_total=.42)
        stalled = dict(self.offer, id=4, machine_id=22, dph_total=.41)
        expensive = dict(self.offer, id=5, dph_total=.78, inet_down_cost=0.)
        tariff = dict(self.offer, id=7, dph_total=.43, inet_up_cost=.021)
        self.api.call.return_value = dict(offers=[expensive, rejected, stalled, tariff, self.offer])
        self.api.instances.return_value = [dict(label='trace7-neural-previous')]
        best, rate = self.select()
        self.assertEqual((best, rate), (self.offer, self.offer['dph_total']))
        self.api.instances.assert_not_called()
        self.api.rent.assert_not_called()
        self.watch.assert_not_called()
        self.assertFalse((self.folder / 'lease.json').exists())
        with self.assertRaisesRegex(RuntimeError, 'existing neural rental'):
            self.launch()
        self.api.instances.return_value = []
        lease, _, actual = self.launch()
        self.assertEqual((actual, lease['hourly_limit']), (best, rate))

    def test_preflight_refuses_only_rejected_offer_until_cooldown_ends(self):
        prior = self.root / 'cloud-old' / 'attempt-old' / 'lease.json'
        prior.parent.mkdir(parents=True)
        v._write(prior, dict(offer=6, market='on-demand', rejected=True, submitted=self.now - 60))
        closed = prior.with_suffix('.closed')
        closed.touch()
        os.utime(closed, (self.now, self.now))
        for action in (self.select, self.launch):
            with self.assertRaisesRegex(RuntimeError, 'No suitable offers'):
                action()
        self.api.rent.assert_not_called()
        self.watch.assert_not_called()
        self.clock.time.return_value = self.now + 901
        self.assertEqual(self.select()[0], self.offer)

    def test_exact_two_ordered_by_total_and_filtered_before_rent(self):
        changes = [dict(num_gpus=1), dict(num_gpus=3), dict(gpu_name='RTX 4080'), dict(cpu_ram=47999),
                   dict(cpu_cores_effective=31.99), dict(cpu_ram=float('nan')), dict(direct_port_count=0),
                   dict(verification='unverified'), dict(reliability2=.95)]
        invalid = [dict(self.offer, dph_total=.1, **change) for change in changes]
        more = dict(self.offer, id=5, gpu_name='RTX 5090', dph_total=.76, inet_up_cost=0.)
        self.api.call.return_value = dict(offers=[*invalid, more, self.offer])
        self.assertEqual(self.api.offers(48, 6, market='on-demand', gpus=2), [self.offer, more])
        query = self.api.call.call_args.args[2]
        self.assertEqual((query['num_gpus'], query['allocated_storage'], query['type']),
                         ({'eq': 2}, 48, 'on-demand'))
        lease, _, _ = self.launch()
        self.assertEqual((lease['offer'], lease['gpus'], lease['hourly_limit']), (6, 2, .724444))
        self.assertAlmostEqual(lease['reserved_24h'], 6 * .724444 + 2.5 + 1)
        self.assertEqual(self.api.rent.call_args.args[:2], (self.offer, 48))

    def test_no_fallback_to_undersized_bid_or_overpriced_rental(self):
        for args in (dict(market='bid', gpus=2), dict(market='on-demand', gpus=True),
                     dict(market='on-demand', gpus=3)):
            with self.assertRaises(ValueError):
                self.api.offers(48, 6, **args)
        self.api.call.assert_not_called()
        with self.assertRaisesRegex(RuntimeError, 'rates'):
            self.launch(.72)
        self.api.call.return_value = dict(offers=[dict(self.offer, num_gpus=1)])
        with self.assertRaisesRegex(RuntimeError, 'No usable'):
            self.launch()
        self.watch.assert_not_called()
        self.api.rent.assert_not_called()

    def test_actual_resource_minima_and_watchdog(self):
        lease, path, _ = self.launch()
        item = dict(self.offer, id=77, label=lease['label'], actual_status='running', is_bid=False)
        v._check_terms(item, lease)
        for change in (dict(cpu_ram=None), dict(cpu_ram=47999), dict(cpu_cores_effective=31),
                       dict(num_gpus=1), dict(num_gpus=4), dict(is_bid=True), dict(dph_total=.73)):
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                v._check_terms(dict(item, **change), lease)
        self.api.instances.return_value = [dict(item, cpu_cores=64, cpu_cores_effective=16)]
        with patch.object(v, 'release') as release:
            v.watchdog(self.api, path)
            release.assert_called_once_with(self.api, path)

    def test_renewal_counts_the_past_day_once_and_another_dual_transfer(self):
        lease, path, _ = self.launch()
        lease['observed'] = True
        v._write(path, lease)
        # A long-lived worker is now 30 minutes from its renewed deadline.
        now = self.now + 30 * 3600
        v._write(path.with_suffix('.project'), dict(lease=lease, until=now + 1800))
        self.assertEqual(v.renew(path, lease, now), now + 6 * 3600)
        grant = json.loads(path.with_suffix('.project').read_bytes())
        self.assertAlmostEqual(grant['reserved_24h'], .724444 * (24 + 6) + 5 + 1)
        with self.assertRaisesRegex(RuntimeError, 'budget'):
            v.day_reservation(self.root, now, 360, 1.20, gpus=2)
        # A legacy single contract also contributes to this one shared limit.
        other = self.root / 'single' / 'attempt-old' / 'lease.json'
        other.parent.mkdir(parents=True)
        v._write(other, dict(id=66, label='trace7-neural-' + 'f'*32,
                             submitted=now - 4 * 3600, deadline=now, rate=.5))
        with self.assertRaisesRegex(RuntimeError, 'budget'):
            v.day_reservation(self.root, now, 360, .724444, gpus=2)


if __name__ == '__main__':
    unittest.main()
