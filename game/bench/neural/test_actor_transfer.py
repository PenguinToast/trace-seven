"""Exact-menu checks of the E662 actor diagnostic and held-out selection."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_transfer as probe
from update_transfer import tangent


def observation(p, q, move, *, value=0., result=1):
    n = len(p)
    logits = np.log(np.array([p, p, q])[:, None, :])
    row = tangent(logits, np.array([n]), np.array([move]))[0]
    return [0, 0, n, 2, result, value, *row]


class ActorTransfer(unittest.TestCase):
    def test_clipped_loss_and_entropy_estimator_over_all_moves(self):
        p = np.array([.1, .2, .7])
        q = np.array([.35, .12, .53])
        for result in (1, -1):
            by_choice = np.stack([probe.game(np.array([observation(p, q, m, result=result)]), 0)
                                  for m in range(len(p))])
            # The fitted direction is the parent in this fixture. Both that
            # endpoint and the sibling mixture at zero have zero gain.
            np.testing.assert_allclose(by_choice[:, :2, 1:], 0., atol=1e-14)
            for j, weight in enumerate(probe.GRID, 1):
                mix = (1-weight)*p + weight*q
                ratio = mix/p
                clipped = np.minimum(result*ratio, result*ratio.clip(.8, 1.2)) - result
                ent = .003*(p @ np.log(p) - mix @ np.log(mix))
                kl = .2*(p @ np.log(p/mix))
                rows = by_choice[:, j]
                np.testing.assert_allclose(rows[:, probe.CLIPPED], clipped, atol=1e-14)
                self.assertAlmostEqual(p @ rows[:, probe.PENALTY], kl)
                self.assertAlmostEqual(p @ rows[:, probe.BONUS], ent)
                self.assertAlmostEqual(p @ probe.score(rows), p @ clipped - kl + ent)
            np.testing.assert_allclose(by_choice[:, -1, probe.FULL], kl)

    def test_forced_and_other_seat_rows_consume_no_credit(self):
        first = observation([.5, .5], [.55, .45], 0)
        forced = observation([1.], [1.], 0, value=.9)
        other = observation([.2, .8], [.8, .2], 1, result=-1)
        other[1] = 1
        final = observation([.4, .6], [.4, .6], 1, value=-.5)
        rows = np.array([first, forced, other, final])
        endpoint = probe.game(rows, 0)[-1]
        self.assertEqual(endpoint[probe.N], 2)
        self.assertAlmostEqual(endpoint[probe.RAW], .1*np.float32(.8 - .2*.5))
        rows[0, 13] += .02
        with self.assertRaisesRegex(ValueError, 'KL'):
            probe.game(rows, 0)

    def test_refit_on_opposite_cohort_in_every_draw(self):
        fit = np.zeros((2, len(probe.GRID), probe.FULL+1))
        fit[:, :, probe.N] = 100
        test = fit.copy()
        fit[0, 1, probe.CLIPPED], fit[1, 3, probe.BONUS] = 2, 1
        fit[1, 2, probe.CLIPPED], fit[1, 2, probe.PENALTY] = 3, 3
        test[:, :, probe.CLIPPED] = probe.GRID
        # Test always prefers the full endpoint, but it cannot select it.
        weights, held_out = probe.crossfit(fit, test)
        np.testing.assert_array_equal(weights, [.1, .3])
        np.testing.assert_array_equal(probe.score(held_out), [.1, .3])


if __name__ == '__main__':
    unittest.main()
