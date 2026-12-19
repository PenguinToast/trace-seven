"""Check the projected risk calculation against exhaustive held-out targets."""
from itertools import product
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_risk as risk


class CreditRisk(unittest.TestCase):
    def test_expected_error_of_an_update_mean(self):
        # Enumerate all size-three batches from two equally probable games.
        # The terminal control varies even for a perfect constant estimator.
        ix = np.array(list(product((0, 1), repeat=3)))
        x, y = np.array([1., 4.]), np.array([-2., 8.])
        unit = np.ones((1, 3), int)
        for signal in (x, y, y*0+y.mean()):
            estimates = [risk.estimate(signal[i], y[i], unit)['risk'][0] for i in ix]
            truth = np.mean((signal[ix].mean(1)-y.mean())**2)
            self.assertAlmostEqual(np.mean(estimates), truth)
        self.assertLess(min(estimates), 0)

    def test_shared_counts_and_unequal_directions(self):
        # Identical scores with opposite signs must retain the same bias cost.
        x, y = np.array([-2., 2., 3.]), np.array([-5., 0., -3.])
        draws = np.array([[1, 1, 1], [2, 1, 0], [3, 0, 0]])
        report = risk.estimate(x, y, draws)
        for j, counts in enumerate(draws):
            explicit = risk.estimate(np.repeat(x, counts), np.repeat(y, counts), draws[:1])
            self.assertAlmostEqual(explicit['risk'][0], report['risk'][j])
        lanes = [dict(base=s*x, shifted=s*x, terminal=s*y) for s in (1, -1)]
        out = risk.summary(lanes, draws)
        self.assertEqual(out['base']['gap'], 0)
        self.assertGreater(out['base']['squared_bias'], 0)
        self.assertEqual(out['shifted']['minus_base'], 0)
        self.assertEqual(out['terminal']['squared_bias'], 0)


if __name__ == '__main__':
    unittest.main()
