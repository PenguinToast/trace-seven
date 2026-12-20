"""Check the crossover with unequal arm sizes, a cold start and linear drift."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dispatch_timing import summarize


def fixture(saving):
    learners = {}
    for slot, arm in enumerate('ab'):
        rows = []
        scale = .1 * (slot+1)
        for i in range(24):
            dispatch = ('ABBA' if slot == 0 else 'BAAB')[i % 4] == 'A'
            read = 25 + slot*(10+i) - saving*dispatch + (1000 if i < 4 else 0)
            rows.append(dict(index=i, delayed=dispatch, batches=1000, neural_steps=round(scale*1e6),
                             read_s=scale*read, inference_s=scale*30, sample_record_s=scale*5,
                             seconds=scale*(read+45)))
        learners[arm] = dict(primary=rows, games=10368, decisions=1000000)
    return dict(learners=learners, games=20736, decisions=2000000,
                seconds=1000., games_h=20736*3.6, decisions_s=2000.)


class DispatchTimingTest(unittest.TestCase):
    def test_equal_index_contrast_balances_unequal_arms_and_preserves_wall(self):
        data = summarize(dict(control=fixture(2), two_step=fixture(-3)))
        report = data['control']
        self.assertEqual(report['wall']['games'], 20736)
        self.assertEqual(report['warm']['stock']['rows'], 3000000)
        self.assertEqual(report['warm']['dispatch']['updates'], 20)
        self.assertEqual(report['paired']['faster'], 10)
        self.assertEqual([r['first'] for r in report['blocks']], [4, 8, 12, 16, 20])
        for block in report['blocks']:
            self.assertAlmostEqual(block['mean_s_per_million_rows']['seconds'], -2)
            self.assertAlmostEqual(block['mean_s_per_million_rows']['read_s'], -2)
        self.assertAlmostEqual(data['two_step']['paired']['mean_s_per_million_rows']['seconds'], 3)
        # The larger arm has twice as many rows per update. A mean of
        # per-update rates would give a different answer.
        baseline = (70 + 2*(70+10+13.5))/3
        self.assertAlmostEqual(report['warm']['stock']['rows_s'], 1e6/baseline)
        self.assertAlmostEqual(report['warm']['dispatch_minus_stock']['rows_s_pct'], 200/(baseline-2))

    def test_reject_missing_or_mislabeled_dispatch_and_invalid_clock(self):
        for key, value in [('delayed', True), ('read_s', float('nan')), ('seconds', 1)]:
            case = fixture(2)
            case['learners']['b']['primary'][4][key] = value
            with self.assertRaises(ValueError):
                summarize(case)
        short = fixture(2)
        short['learners']['a']['primary'].pop()
        with self.assertRaises(ValueError):
            summarize(short)
