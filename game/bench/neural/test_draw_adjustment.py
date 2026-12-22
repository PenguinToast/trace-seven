"""Direct checks on the horizon, fold and draw rules for E1327."""
import unittest

import numpy as np

from draw_adjustment import controls, folds, center, score


class Credit(unittest.TestCase):
    def test_boundaries_skips_and_terminal(self):
        # Skip turn 3. No choice on turn 4 contributes to the turn 2 two-round target.
        game = [0, 0, 0, 0, 0, 1, 1]
        turn = [1, 1, 2, 2, 4, 1, 2]
        inc = np.arange(1, 8)[:, None] * np.array([1, 10, 100])
        np.testing.assert_array_equal(controls(game, turn, inc),
                                      [[2, 27, 1400], [0, 7, 1200], [4, 40, 900], [0, 0, 500],
                                       [0, 0, 0], [0, 7, 700], [0, 0, 0]])

    def test_unequal_action_bins_center_exactly(self):
        z = np.tile([-1., 12., 8.], (8, 1))
        p = np.tile([1/8, 5/8, 2/8], (8, 1))
        c = center(z, p, np.repeat([0, 1, 2], [1, 5, 2]))
        self.assertEqual(c.sum(), 0)
        self.assertAlmostEqual(c[0], -1-(-1+60+16)/8)
        with self.assertRaises(ValueError):
            center(z, p*.5, np.zeros(8, int))

    def test_training_never_includes_same_registration_or_check_panel(self):
        ids = np.tile(np.arange(430), 4)
        visits = np.zeros(len(ids))
        for train, test in folds(ids):
            self.assertFalse(set(ids[train]) & set(ids[test]))
            self.assertFalse((ids[train] % 3 == 0).any())
            visits[test] += 1
        np.testing.assert_equal(visits, np.ones(len(ids)))

    def test_switches_use_only_preferences_including_ties(self):
        class Mean:
            def estimate(self, rows, mask):
                return rows[mask].mean()

        eligible = np.arange(576) < 3
        y = np.zeros((5, 576))
        y[:, :3] = [-1, 1, 1]
        result = score(Mean(), eligible, y, y, np.array([1., 0., -1.]), np.array([-1., 0., 0.]))
        self.assertEqual(result['adjusted']['net'], [1]*5)
        self.assertEqual(result['raw']['net'], [-1]*5)
        self.assertAlmostEqual(result['win_change'], 200/576)


if __name__ == '__main__':
    unittest.main()
