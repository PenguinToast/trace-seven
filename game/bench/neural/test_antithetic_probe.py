"""Check the actual two-coin law, weighting and per-game reach accounting."""
from itertools import product
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from antithetic_probe import coverage, energy
from paired_credit import advantage


class AntitheticTest(unittest.TestCase):
    def test_reflected_and_independent_coins_at_equal_continuation_cost(self):
        # For probabilities that are multiples of 1/8, midpoint quadrature
        # enumerates each outcome of (U, 1-U) with its exact probability.
        coins = (np.arange(8)+.5)/8
        a = np.array([[.2, -.8], [.7, .1]])
        for p in (0., .125, .5, .875, 1.):
            result = energy(np.array([p]), a[None])
            g = a*np.array([-p, 1-p])

            def sample(u, v):
                return (g[0, int(u < p)]+g[1, int(v < p)])/2

            estimates = dict(
                same_world_iid=[sample(u, v) for u, v in product(coins, repeat=2)],
                complementary=[sample(u, 1-u) for u in coins],
                both_independent=[(1-p)*g[i, 0]+p*g[1-i, 1] for i in (0, 1)],
                both_shared=[(1-p)*g[i, 0]+p*g[i, 1] for i in (0, 1)])
            for key, values in estimates.items():
                self.assertAlmostEqual(np.mean(values), p*(1-p)*(a[:, 1]-a[:, 0]).mean())
                self.assertAlmostEqual(2*np.mean(np.square(values)), result[key][0])
            reverse = energy(np.array([1-p]), a[None, :, ::-1])
            for key, value in result.items():
                np.testing.assert_allclose(reverse[key], value, atol=1e-15)

    def test_same_world_can_be_redundant_even_when_coin_is_complementary(self):
        p = np.array([.5, .5])
        # First root has pure coin noise. At the second, either choice
        # gives the same logit gradient, so repeating it costs twice.
        a = np.array([[[1., 1.]]*2, [[-1., 1.]]*2])
        report = energy(p, a)
        np.testing.assert_allclose(report['complementary']/report['single'], [0., 2.])

    def test_first_binary_after_voluntary_skip_uses_full_suffix_and_counts_misses(self):
        rows = np.zeros((11, 7))
        rows[:, 2] = [2, 1, 2, 2, 2, 3, 2, 2, 2, 1, 2]
        rows[:, 4] = 1
        rows[:, 6] = .5
        rows[6, 1] = rows[10, 1] = 1
        rows[7, 6] = .75
        # After four Corp decisions, index 5 is not binary and 6 is
        # Runner. Pick 7. Indices 8,9,10 all contribute to suffix cost.
        values = coverage(rows, 0)
        np.testing.assert_equal(values[:3], [7, 6, 6])
        a = advantage(np.zeros(7), 1.).astype(np.float32).astype(float)
        mass = 2*(.25*a[5])**2
        np.testing.assert_allclose(values[-5:], [11, .25, mass/4, mass/12, .75])
        np.testing.assert_allclose(coverage(rows, 1)[-4:], np.zeros(4))


if __name__ == '__main__':
    unittest.main()
