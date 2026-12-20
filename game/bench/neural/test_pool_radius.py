"""Exact small menus for the held-out E717 radius control."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pool_radius as radius
from test_actor_transfer import observation


class RadiusTest(unittest.TestCase):
    def test_binary_is_exact_and_larger_menus_recover_kl_in_expectation(self):
        for parent, child in (([.98, .02], [.9, .1]), ([.1, .3, .6], [.5, .4, .1])):
            p, q = np.array(parent), np.array(child)
            endpoint = p @ np.log(p/q)
            for f in (0., .39, .71, 1.):
                actual = p @ np.log(p/((1-f)*p+f*q))
                fixed, sampled = radius.distances(p, np.full(len(p), len(p) == 2), q/p-1, endpoint, f)
                self.assertAlmostEqual(p @ sampled, actual)
                self.assertAlmostEqual(p @ fixed, actual)
                if len(p) == 2 or f in (0., 1.):
                    np.testing.assert_allclose(fixed, actual, atol=1e-14)

    def test_refit_on_each_draw_uses_kl_only_and_rejects_extrapolation(self):
        grid = np.zeros((2, len(radius.GRID), 4))
        grid[:, :, radius.KL] = radius.GRID**2
        grid[:, :, radius.RAW] = -radius.GRID
        target = grid[[0, 1], [41, 86]].copy()
        target[:, radius.RAW] = 900
        fraction, matched = radius.match(grid, target)
        np.testing.assert_allclose(fraction, [.41, .86])
        np.testing.assert_allclose(matched[:, radius.RAW], -fraction)
        target[0, radius.KL] = 1.1
        with self.assertRaisesRegex(ValueError, 'monotone'):
            radius.match(grid, target)

    def test_chronological_credit_and_sibling_only_match_e665(self):
        a = observation([.6, .4], [.3, .7], 1)
        b = observation([.1, .3, .6], [.5, .2, .3], 0, value=-.4)
        forced = observation([1.], [1.], 0, value=.7)
        rows = np.array([a, forced, b])
        with patch.object(radius.score, 'GAMES', 1):
            count, curves = radius.curves(rows, rows, 0)
        self.assertEqual(count.tolist(), [2])
        score = radius.score
        own, sibling = score.game(rows, 0)[[0, -1]]
        for line, ref in zip(curves[0, -3:], (sibling, own, sibling), strict=True):
            np.testing.assert_allclose(line[:3], [ref[score.RAW], ref[score.CLIPPED], ref[score.FULL]/.2],
                                       atol=1e-14)


if __name__ == '__main__':
    unittest.main()
