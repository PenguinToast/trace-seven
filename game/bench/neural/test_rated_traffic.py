"""Prospective dual-lease file charges. No live account or network."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_traffic as traffic
import rated_traffic as rated

GB = 10**9


class Quote(unittest.TestCase):
    def setUp(self):
        self.path = Path(self.enterContext(tempfile.TemporaryDirectory())) / 'lease.json'
        self.lease = dict(label='trace7-neural-'+'1'*32, id=17, machine=8, gpu='RTX 4090', rate=.76,
                          gpus=2, market='on-demand')
        self.path.write_text(json.dumps(self.lease))
        self.guard = Mock()
        self.api = Mock()
        self.row = dict(label=self.lease['label'], id=17, machine_id=8, actual_status='running',
                        gpu_name=self.lease['gpu'], num_gpus=2, dph_total=.76, is_bid=False,
                        cpu_cores_effective=40, cpu_ram=90000, inet_up_cost=.004, inet_down_cost=.003)
        self.api.instances.return_value = [self.row]
        self.now = traffic.DAY_NS
        self.enterContext(patch.object(traffic.time, 'time_ns', side_effect=self.clock))
        self.plain = traffic.TransferBudget(self.path)

    def clock(self):
        self.now += 1
        return self.now

    def priced(self):
        return rated.QuotedBudget(self.path, self.api, self.lease, self.guard)

    def test_retries_and_restarts_preserve_full_legacy_charge(self):
        self.plain.reserve(99*GB)
        prior = json.loads(self.plain.path.read_bytes())
        first = self.priced()
        with self.assertRaisesRegex(RuntimeError, 'budget exhausted'):
            first.reserve(GB+1)
        first.reserve(GB)
        again = self.priced()
        # All previous 99 GB remain at full price. Of the next GB,
        # the existing discounted row buys 750 MB of new headroom.
        with self.assertRaisesRegex(RuntimeError, 'budget exhausted'):
            again.reserve(750_000_001)
        self.assertEqual(again.reserve(750_000_000), 100*GB+750_000_000)
        with self.assertRaisesRegex(RuntimeError, 'budget exhausted'):
            self.plain.reserve(1)
        self.assertEqual(json.loads(first.path.read_bytes())[:1], prior)
        self.assertEqual(self.api.instances.call_count, 2)
        self.now += traffic.DAY_NS
        self.assertEqual(again.reserve(GB), GB)
        self.assertEqual(len(json.loads(again._quotes.read_text())['rows']), 1)

    def test_physical_limit_and_current_price_required(self):
        self.plain.reserve(97*GB)
        b = self.priced()
        b.reserve(3*GB)
        b.reserve(2*GB)
        self.now += rated.TTL
        self.row.pop('inet_down_cost')
        with self.assertRaisesRegex(RuntimeError, 'budget exhausted'):
            b.reserve(1)
        self.row['inet_down_cost'] = .006
        with self.assertRaisesRegex(RuntimeError, 'budget exhausted'):
            self.priced().reserve(1)
        self.row['inet_down_cost'] = .005
        self.assertEqual(self.priced().reserve(GB), rated.GROSS_LIMIT)
        with self.assertRaisesRegex(RuntimeError, 'budget exhausted'):
            self.priced().reserve(1)

    def test_failed_quote_write_leaves_full_price_booking(self):
        self.plain.reserve(99*GB)
        b = self.priced()
        save = traffic.save_ledger

        def broken(path, rows):
            if path == b._quotes:
                raise OSError('full volume')
            save(path, rows)

        with patch.object(traffic, 'save_ledger', broken), self.assertRaises(OSError):
            b.reserve(GB)
        self.assertEqual(self.plain.reserve(0), rated.BASE)
        with self.assertRaisesRegex(RuntimeError, 'budget exhausted'):
            self.priced().reserve(1)

    def test_changed_witness_and_wrong_host_block_new_bookings(self):
        b = self.priced()
        b.reserve(50)
        rows = json.loads(b._quotes.read_text())
        rows['rows'][0][1] += 1
        b._quotes.write_text(json.dumps(rows))
        with self.assertRaisesRegex(RuntimeError, 'corresponding'):
            self.priced().reserve(50)
        self.row['machine_id'] = 12
        with self.assertRaisesRegex(RuntimeError, 'contract'):
            self.priced().reserve(50)
        self.guard.side_effect = RuntimeError('lost claim')
        with self.assertRaisesRegex(RuntimeError, 'lost claim'):
            b.reserve(50)
        self.assertEqual(self.plain.reserve(0), 50)


if __name__ == '__main__':
    unittest.main()
