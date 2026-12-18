"""Reject changed replay, behavior, graph routing, order or allocation limits."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import slots_results as report
from test_actor_results import example as accepted


def example(slot):
    original = accepted(slot)
    volume = report.VOLUMES[slot]
    original[2] = dict(volume=dict(volume), total_bytes=24 << 30, limit_bytes=21 << 30)
    for i, row in enumerate(original[3:]):
        stock = row['mode'] == 'stock'
        row.update(mode='stock' if stock else 'both', peak_allocated=(4+i) << 30,
                   peak_reserved=(5+i) << 30, upload_bytes=report.SHAPES[slot]['stock'])
        row['captures'] = [17] if stock else ([16, 13] if slot == 0 else [16, 12])
        row['calls'] = ([1370] if stock else [604, 766]) if slot == 0 else (
            [1186] if stock else [411, 775])
    return original


class SlotReceipts(unittest.TestCase):
    def test_opposite_orders_preserve_full_schedule_and_warm_pairs(self):
        for slot, job in enumerate(report.slots_plan.jobs()[0]):
            self.assertEqual('--reverse' in job['args'], bool(slot))
            self.assertNotIn('--preflight', job['args'])
            self.assertIn(f'.neural/native-c2/scratch/{slot:04d}.json', job['args'])
            data = report.benchmark(example(slot), slot, 'a'*64)
            self.assertEqual(data['timings']['stock']['cold_s'], 30.)
            self.assertEqual(data['timings']['both']['warm_s'], [3., 5.])
            self.assertEqual(data['warm_reduction_pct'], 20.)
            self.assertEqual(data['peak_reserved'], 10 << 30)

    def test_missing_graph_or_reordered_work_fails_even_with_same_digest(self):
        for row, key, changed in [
                (0, 'cuda_graphs', False), (0, 'checkpoint', '7'*64), (1, 'frames', 8),
                (2, 'limit_bytes', 24 << 30), (3, 'peak_allocated', 10 << 30),
                (3, 'calls', [410, 776]), (4, 'captures', [16]), (4, 'mode', 'both'),
                (4, 'digest', 'f'*64), (5, 'peak_reserved', 22 << 30), (5, 'fallback', 0),
                (6, 'upload_bytes', report.SHAPES[1]['compact']), (6, 'peak_reserved', 2 << 30),
                (7, 'wall_s', float('inf')), (8, 'readback_bytes', 0), (8, 'rows_s', .1)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                records = example(1)
                records[row][key] = changed
                report.benchmark(records, 1, 'a'*64)
        for where, key in [('volume', 'projected_rows'), ('replay', 'recovered')]:
            records = example(1)
            records[2 if where == 'volume' else 1][where][key] -= 1
            with self.assertRaises(ValueError):
                report.benchmark(records, 1, 'a'*64)


if __name__ == '__main__':
    unittest.main()
