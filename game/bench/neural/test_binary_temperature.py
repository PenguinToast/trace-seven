"""The one-menu intervention compares distributions, including the unchosen alternative."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from binary_temperature import game, weight
from paired_credit import advantage


class LocalEffect(unittest.TestCase):
    def test_mixture_derivative_enumerating_both_outcomes(self):
        # The gradient is invariant to any pre-action value baseline.
        p = np.array([.23, .77])
        outcome = np.array([-.4, .9])
        def target(t):
            q = p**(1/t)
            return (q @ outcome)/q.sum()
        for baseline in [0, .9, -1]:
            self.assertAlmostEqual(p @ (weight(p)*(outcome-baseline)), target(.3)-target(.6))
        np.testing.assert_array_equal(weight(np.array([.5, 1.])), [0., 0.])
        with self.assertRaises(ValueError):
            weight(np.array([0., .5]))

    def test_credit_sees_larger_menus_but_no_forced_or_opposing_decisions(self):
        rows = np.array([[0, 0, 2, 2, -1, .1, .8],
                         [0, 1, 2, 2,  1, .6, .1],
                         [0, 0, 1, 6, -1, .7, 1.],
                         [0, 0, 5, 2, -1, .9, .2],
                         [0, 0, 2, 2, -1, .2, .04]])
        all_moves, near, far = game(rows, 0)
        np.testing.assert_allclose(all_moves, near+far)
        self.assertEqual((all_moves[0], near[0], far[0]), (2, 1, 1))
        expected = advantage(np.array([.1, .9, .2]), -1)
        self.assertAlmostEqual(near[3], expected[0]*weight(.8))
        self.assertAlmostEqual(far[3], expected[-1]*weight(.04))
