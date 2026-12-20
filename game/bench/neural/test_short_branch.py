"""Protect prefix censoring, score expectation and path cost accounting."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from short_branch import energy, prefix, work


class ShortBranchTest(unittest.TestCase):
    def test_no_terminal_information_after_cutoff(self):
        self.assertEqual(prefix([], 1., 1), 1.)
        self.assertAlmostEqual(prefix([.25], -1., 2), -.75)
        for end in (-1., 1.):
            self.assertAlmostEqual(prefix([.25, .75, -1.], end, 2), .65)
            self.assertEqual(prefix([.25, .75], end, 1), .25)

    def test_one_baseline_per_menu_and_exact_last_step(self):
        p = np.array([.2, .8])
        a = np.array([[[-.4, .7], [-.3, .1]], [[.7, -.4], [.1, -.3]]])
        out = energy(p, a, a)
        slope = (.2*.8)**2 * (1.1**2 + .4**2)/2
        np.testing.assert_allclose(out['both'], slope)
        np.testing.assert_allclose(out['favorite'], slope/.2)
        unchanged = energy(p, a, np.zeros_like(a))
        np.testing.assert_allclose(unchanged['ordinary'], unchanged['favorite'])
        np.testing.assert_allclose(unchanged['ordinary'], unchanged['both'])

    def test_estimated_branch_rows_include_opponent_and_forced_decisions(self):
        rows = np.zeros((8, 7))
        rows[:, 2] = [2, 1, 3, 2, 2, 1, 3, 1]
        rows[:, 4] = 1
        rows[:, 6] = [.8, 1, .2, .5, .2, 1., .4, 1.]
        rows[[2, 3], 1] = 1
        # The sampled favorite at 0 needs four rows to the next
        # voluntary decision and six to the second. The nonfavorite
        # at 4 contributes no observed favorite prefix.
        result = work(rows, 0)
        np.testing.assert_allclose(result[:4], [8, 3, 2, .4])
        np.testing.assert_allclose(result[-4:], [.25*4, .25*6, .25*7, .25*7])


if __name__ == '__main__':
    unittest.main()
