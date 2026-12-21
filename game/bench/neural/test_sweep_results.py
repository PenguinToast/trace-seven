"""E1100. Separate within-device verifier effects from unequal GPU speeds."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sweep_results as results
from sweep_compare import compare
from sweep_gate import compact


def clocks():
    both = []
    for device in range(2):
        rows, start = [], 1797858220.25 + device
        for i in range(16, 240, 16):
            smaller = compact(device, i)
            elapsed = (1+device)*(100 if smaller else 110)
            repair = int(i == 16)
            rows.append(dict(start=i, compact=smaller, unix_start=start,
                             seconds=elapsed, interior_s=elapsed*7/8,
                             decisions=32*70000, interior_decisions=28*70000,
                             games=32*432, interior_games=28*432, repairs=repair, joined=32-repair))
            start += elapsed
        both.append(rows)
    return both


class SweepResults(unittest.TestCase):
    def test_trims_keep_all_periods_and_pool_one_ratio_per_pair(self):
        data = compare(clocks())
        self.assertEqual(data['cluster_starts'], list(range(16, 240, 32)))
        for cell in data['pooled']['cells'].values():
            self.assertEqual((cell['games'], cell['interior_games']), (193536, 169344))
            self.assertEqual((cell['repairs'], cell['joined']), (1, 447))
        for stats in [*data['devices'], data['pooled']]:
            for effect in stats['effects'].values():
                self.assertEqual(len(effect['cluster_pct']), 7)
                self.assertAlmostEqual(effect['gain_pct'], 10)
                for bound in effect['paired95_pct']:
                    self.assertAlmostEqual(bound, 10)

    def test_wrong_mode_clock_counts_or_devices_fail_closed(self):
        for key, bad in [('compact', False), ('unix_start', 1797858220.55), ('seconds', float('nan')),
                         ('games', 0), ('joined', 32), ('interior_games', 28*431)]:
            blocks = clocks()
            blocks[0][0][key] = bad
            with self.subTest(key=key), self.assertRaises(ValueError):
                compare(blocks)
        for groups in (clocks()[::-1], clocks()[:1], [row[1:] for row in clocks()]):
            with self.assertRaises(ValueError):
                compare(groups)

    def test_restart_keeps_games_and_drops_entire_contrast(self):
        devices = [dict(blocks=None, resumed=True), dict(blocks=clocks()[1], resumed=False)]
        with patch.object(results, '_checked', return_value=dict(devices=devices, pooled=None, games=414720)):
            report = results.report(Path('fixture'))
        self.assertIsNone(report['verifier'])
        self.assertEqual(report['games'], 414720)
        self.assertTrue(all('blocks' not in row for row in report['devices']))
