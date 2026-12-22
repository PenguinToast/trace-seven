"""E1267. Check equal-cost allocation and separation from scoring data."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_budget as budget


class Budget(unittest.TestCase):
    def test_skip_and_terminal_padding(self):
        roots = [None, dict(future=[[-.5, .25], []]), dict(future=[[1.], [-1.]])]
        wins = np.array([[1, 1], [0, 1], [0, 0]])
        actual = budget.targets(roots, wins)
        np.testing.assert_array_equal(actual, [[0, 0, 0], [-.75, -.375, -1], [1, 0, 0]])
        roots[1]['future'][1].append(float('nan'))
        with self.assertRaises(ValueError):
            budget.targets(roots, wins)

    def test_whole_registrations_and_equal_total_coverage(self):
        ids = np.tile(np.arange(430), 4)
        groups = budget.split(ids)
        seen = groups.sum(0)
        self.assertTrue((seen[ids % 3 == 0] == 0).all())
        self.assertTrue((seen[ids == 428] == 0).all())
        self.assertTrue((groups.sum(1) == 380).all())
        for i in range(1, 4):
            np.testing.assert_array_equal(groups[:, :430], groups[:, i*430:(i+1)*430])
        active = ids % 13 != 0
        self.assertEqual(3*int((groups & active).sum()), 3*int((seen.astype(bool) & active).sum()))

    def test_allocation_rotates_data_instead_of_blending_selections(self):
        x = np.ones((5, 1))
        groups = np.eye(3, 5, dtype=bool)
        held = np.array([False, False, False, True, False])
        active = np.ones(5, bool)
        labels = np.zeros((3, 5, 3))
        labels[0, 0] = 1.
        labels[1, 0] = 1.
        labels[2, 1] = -1.
        def fit():
            return budget.forecasts(x, labels, active, held, groups)
        f = fit()
        self.assertEqual((f['broad'][:, 0, 0] < 0).tolist(), [False, False, True])
        self.assertEqual((f['deep'][:, 0, 0] < 0).tolist(), [False, True, False])
        self.assertGreater(f['combined'][0, 0, 0], 0)
        labels[:, 3:, :] = -1.
        for k, v in fit().items():
            np.testing.assert_array_equal(v, f[k])
        groups[0, 3] = True
        with self.assertRaises(ValueError):
            fit()
