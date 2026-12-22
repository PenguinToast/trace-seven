"""Exact mixture checks for paired trajectory effects."""
import math
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_density import evaluation


class Contrast(unittest.TestCase):
    def test_two_point_law_matches_expected_difference_and_all_centers(self):
        # Observed outcomes have probabilities (3/4, 1/4) and (1/4, 3/4).
        # Keep perfect coupling on the two unchanged deals.
        wins = np.array([[1., 1., 1., 0.], [1., 0., 0., 0.]])
        odds = (2*wins-1)*math.log(3)
        row = evaluation(wins, odds, 1)
        for key in ('pp', 'raw_pp', 'center0_pp', 'center1_pp', 'joint_pp', 'maximum'):
            self.assertAlmostEqual(row[key], .5 if key == 'maximum' else 50.)
        self.assertAlmostEqual(row['excess'], 0.)
        self.assertAlmostEqual(row['moment_error'], 0.)
        np.testing.assert_allclose(row['paired95'], [50., 50.])

    def test_equal_laws_can_generate_different_winners(self):
        wins = np.array([[1., 1., 1., 0., 1.], [1., 0., 0., 0., 0.]])
        row = evaluation(wins, np.zeros_like(wins), 2)
        self.assertEqual(row['raw_pp'], 60.)
        self.assertEqual((row['pp'], row['joint_pp'], row['rms']), (0., 0., 0.))
        self.assertEqual(row['joint_omit_pp'], [0., 0.])

    def test_joint_block_sums_log_weights_before_tanh_including_tail(self):
        wins = np.ones((2, 5))
        odds = np.array([[30., -30., 0., 0., math.log(3)], [1., -1., 2., -2., 0.]])
        row = evaluation(wins, odds, 2)
        self.assertAlmostEqual(row['joint_pp'], 5.)
        np.testing.assert_allclose(row['joint_omit_pp'], [0., 25./3])
        odds[0, 0] = np.nan
        with self.assertRaises(ValueError):
            evaluation(wins, odds, 2)


if __name__ == '__main__':
    unittest.main()
