"""E732 training-only smoothing, KL matching and frozen-path reach."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from reach_exploration import centered, match, measure, np


class ReachExploration(unittest.TestCase):
    def test_shrinkage_uses_offered_games_and_keeps_unseen_neutral(self):
        scale = centered(np.array([0., 10., 100., 110.]), np.array([0., 0., 0., 110.]))
        self.assertEqual(scale[0], 0.)
        self.assertGreater(scale[2], scale[1])
        self.assertGreater(scale[1], 0.)
        self.assertLess(scale[3], 0.)
        self.assertAlmostEqual(scale[1], np.log(2))

    def test_match_uses_forward_kl_over_every_menu_including_ineligible(self):
        row = np.repeat([0, 1], 2)
        p = np.array([.5, .5, .25, .75])
        # Odds 3:1 and then no change. Reverse KL would differ.
        q, kl, strength = match(row, p, np.array([1., 0., 0., 0.]), np.log(4/3)/4, 2.)
        self.assertAlmostEqual(strength, np.log(3))
        np.testing.assert_allclose(q, [.75, .25, .25, .75])
        self.assertAlmostEqual(kl, (p @ np.log(p/q))/2)

    def test_merge_alternatives_then_visits_and_reset_for_each_game(self):
        # Copies start below 1% each but clear it together in menu zero.
        row = np.repeat([0, 1, 2], [3, 2, 2])
        game = np.array([0, 0, 1])
        ids = np.array([1, 1, 1, 1, 0, 1, 2])
        play = np.array([True, True, False, True, False, True, True])
        low = np.array([False, True, False])
        p = np.array([.008, .006, .986, .0001, .9999, .4, .6])
        q = np.array([.2, .3, .5, .1, .9, .4, .6])
        totals, slots = measure(game, row, ids, play, low, p, q)
        self.assertEqual(totals['offered_pairs'], 3)
        self.assertEqual(totals['low_pairs'], 2)
        np.testing.assert_allclose(slots[:2], [.55, .4])
        self.assertAlmostEqual(totals['all_reach'], 1.55)
        self.assertAlmostEqual(totals['added_below_one_percent'], .0999)
        self.assertAlmostEqual(totals['added_below_one_per_mille'], .0999)


if __name__ == '__main__':
    unittest.main()
