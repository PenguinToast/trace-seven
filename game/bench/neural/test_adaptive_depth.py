"""Verify allocation, branch accounting and clustered randomization."""
from itertools import permutations
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import adaptive_depth as study


class Adaptive(unittest.TestCase):
    def test_only_strict_agreement_extends_and_unused_paths_cannot_vote(self):
        first = np.array([1., -.2, .1, 0., 0., -.4])
        second = np.array([.1, -.3, -1., .1, 0., 0.])
        broad = np.array([.1, -.1, .1, -.1, 0., .3])
        deep = np.array([0., .1, -.1, .1, .2, -.1])
        picks, extend = study.choose(first, second, broad, deep)
        np.testing.assert_array_equal(extend, [1, 1, 0, 0, 0, 0])
        np.testing.assert_array_equal(picks['adaptive'], [0, 1, 1, 0, 0, 1])
        np.testing.assert_array_equal(picks['stop'], [1, 0, 1, 0, 0, 1])
        other, _ = study.choose(first, second, np.where(extend, -broad, broad),
                                np.where(extend, deep, 1.))
        np.testing.assert_array_equal(other['adaptive'], picks['adaptive'])

    def test_match_frequency_over_eligible_games_within_stratum_in_every_draw(self):
        eligible = np.array([[1, 1, 1, 0], [1, 1, 0, 0]], bool)
        agree = np.array([[1, 0, 0, 0], [1, 1, 0, 0]], bool)
        draws = np.array([[1, 1, 1, 1], [2, 1, 0, 1], [0, 0, 2, 2]], float)
        depth = np.array([[2., -2., 1., 0.], [7., 3., 0., 0.]])
        breadth = np.array([[-1., 3., -1., 0.], [1., 1., 0., 0.]])
        adapted = np.where(agree, depth, breadth)
        freq = study.counts(draws, agree, eligible)
        expected = []
        for draw in draws.astype(int):
            total = 0.
            for group in range(len(agree)):
                ids = np.repeat(np.arange(4), draw*eligible[group])
                ordered = list(permutations(agree[group, ids]))
                total += adapted[group, ids].sum() - np.mean([
                    np.where(gate, depth[group, ids], breadth[group, ids]).sum() for gate in ordered])
            expected.append(total/(2*draw.sum()))
        np.testing.assert_allclose(study.contrast(draws, adapted, breadth, depth, freq), expected)

    def test_short_terminal_paths_and_swapped_streams(self):
        def make(move, world, end):
            path = dict(end=dict(kind='terminal', steps=end, candidate=move, world=world))
            if end > 3:
                path['one'] = dict(steps=3)
            return path
        live = dict(root=dict(moves=(4, 7)), paths=[make(m, w, 1+w) for w in (0, 1) for m in (4, 7)])
        crossed = [make(m, w, 6+w) for w in (0, 1) for m in (4, 7)]
        np.testing.assert_array_equal(study.simulated_cost(live, crossed),
                                      [[2, 6, 6, 4], [2, 12, 14, 4]])
        with self.assertRaisesRegex(ValueError, 'Missing'):
            study.simulated_cost(live, crossed[1:])

    def test_opposing_depth_preferences_and_no_fork_denominator(self):
        t = np.ones((3, 144))
        active = t.astype(bool)
        active[2] = False
        early = 0.2*active
        other = early.copy()
        other[1] *= -1
        deep = -early
        gains = other*-5
        data = study.compare(early, other, early, deep, gains, active, seed=123)
        self.assertAlmostEqual(data['win_pp']['adaptive_vs_broad']['mean'], 100/3)
        self.assertAlmostEqual(data['win_pp']['adaptive_vs_deep']['mean'], 100/3)
        # The random control already spends the same budget in each group.
        self.assertAlmostEqual(data['win_pp']['adaptive_vs_random']['mean'], 0.)
        with self.assertRaisesRegex(ValueError, 'schedule'):
            study.compare(early, other, early, deep, t, active, seed=123)


if __name__ == '__main__':
    unittest.main()
