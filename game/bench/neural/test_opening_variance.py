"""E1299. The diagnostic must separate shared state from repeatable action effects."""
from itertools import permutations
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import opening_variance as diagnostic


class OpeningVarianceTest(unittest.TestCase):
    def test_forecasts_use_wins_only_when_no_later_opening_remains(self):
        root = dict(value=-.5, future=[[.5], [0., -.5]])
        before, x = diagnostic.values([root, None], np.array([[0, 1], [1, 1]]))
        self.assertEqual(before[0], .25)
        np.testing.assert_array_equal(x[0], [[.75, 0., 0.], [.5, .25, 1.]])
        with self.assertRaises(ValueError):
            diagnostic.values([None], np.array([[0, 1]]))

    def test_fixed_levels_and_gaps_have_distinct_variance(self):
        # Levels .25 and .75 plus a constant half-gap .125.
        x = np.repeat(np.array([[[.375, .125]], [[.875, .625]]]), 3, axis=1)
        y = np.zeros_like(x)
        row = diagnostic.components(x, y, np.full(2, .5), np.arange(2), np.array([[2, 0], [0, 2]]))
        self.assertEqual(row['fraction']['shared']['mean'], .8)
        self.assertEqual(row['fraction']['action']['mean'], .2)
        self.assertEqual(row['fraction']['noise']['mean'], 0.)
        # Resampling a single registration removes only the level variance.
        self.assertEqual(row['fraction']['action']['interval95'], [1., 1.])

    def test_an_in_sample_perfect_forecast_can_harm_both_out_of_draw_scores(self):
        y = np.array([[[1., 0.], [0., 1.], [1., 0.]]])
        before = np.array([.5])
        row = diagnostic.components(y, y, before, np.array([0]), np.ones((2, 1)))
        self.assertAlmostEqual(row['fraction']['action']['mean'], -1/3)
        self.assertAlmostEqual(row['fraction']['noise']['mean'], 4/3)
        brier, contrast = [], []
        for i, j in permutations(range(3), 2):
            a, b = y[0, i]
            c, d = y[0, j]
            brier.append(.25-((a-c)**2+(b-d)**2)/2)
            contrast.append((c-d)**2 - ((a-b)-(c-d))**2)
        self.assertAlmostEqual(row['brier_gain_vs_before']['mean'], np.mean(brier))
        self.assertAlmostEqual(row['gap_mse_gain_vs_zero']['mean'], np.mean(contrast))


if __name__ == '__main__':
    unittest.main()
