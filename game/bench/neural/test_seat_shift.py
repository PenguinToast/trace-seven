"""Exact small-game checks of the whole-seat likelihood diagnostic."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import seat_shift as shift
from update_transfer import tangent


def row(side, mass, sibling, choice=0):
    # Deliberately different own update. Include masked padding.
    n = len(mass)
    logits = np.full((3, 1, n+1), -np.inf)
    logits[:, 0, :n] = np.log([mass, mass[::-1], sibling])
    metrics = tangent(logits, np.array([n]), np.array([choice]))[0]
    return [0, side, n, 2, 1-2*side, .4, *metrics]


class SeatShift(unittest.TestCase):
    def test_exact_win_change_with_early_stop_and_inaccurate_critic(self):
        # First choice A wins immediately. B wins only with B2. An update
        # played at every decision differs from mixing entire games.
        for mix in (0., .5, 1.):
            expected = (.3+.2*mix)+(.7-.2*mix)*(.4-.3*mix)
            raw = controlled = mass = 0.
            for policy, child, win in (([.3], [.5], 1), ([.7, .6], [.5, .9], 0),
                                       ([.7, .4], [.5, .1], 1)):
                p = np.array(policy)
                q = np.array(child)
                w, estimate = shift.path(np.log(q/p), np.array([.84, .02][:len(p)]), win, mix)
                np.testing.assert_allclose(w, np.cumprod((1-mix)+mix*q/p))
                mass += p.prod()*w[-1]
                raw += p.prod()*(w[-1]-1)*win
                controlled += p.prod()*estimate[-1]
            self.assertAlmostEqual(mass, 1.)
            self.assertAlmostEqual(raw, expected-.58)
            self.assertAlmostEqual(controlled, expected-.58)

    def test_chronological_cap_ignores_opponent_and_forced_decisions(self):
        first = row(0, [.5, .3, .2], [.2, .6, .2])
        other = row(1, [.2, .8], [.8, .2])
        forced = row(0, [1.], [1.])
        last = row(0, [.4, .6], [.7, .3])
        same = row(0, [.8, .2], [.8, .2])
        rows = np.array([first, other, forced]+[same]*31+[last])
        corp, runner = [shift.game(rows, seat) for seat in (0, 1)]
        np.testing.assert_array_equal(corp[1, :, shift.N], [32, 33, 33])
        np.testing.assert_allclose(corp[1, :, shift.W], [.4, .7, .7])
        np.testing.assert_allclose(corp[0, :, shift.W], [.7, .9625, .9625])
        np.testing.assert_allclose(runner[1, :, shift.W], 4.)
        np.testing.assert_allclose(runner[1, :, shift.CONTROLLED], -2.1)
        np.testing.assert_allclose(corp[1, :, shift.KL], [first[-1], first[-1]+last[-1], first[-1]+last[-1]])
        for i, j in [(1, shift.DIVERGENCE), (2, 6), (0, 4)]:
            broken = rows.copy()
            broken[i, j] += .1
            with self.assertRaises(ValueError):
                shift.game(broken, int(rows[i, 1]))

    def test_resample_same_index_across_lanes_but_keep_individual_second_moments(self):
        # Two opposite lanes. Registration resampling preserves a mean
        # weight of one but the four individual weights are not equal.
        def sample(q):
            rows = np.array([row(0, [.5, .5], [q, 1-q]), row(1, [.5, .5], [.5, .5])])
            return [shift.game(rows, s) for s in (0, 1)]

        a, b = sample(.25), sample(.75)
        lanes = np.array([[a, b], [b, a]])
        out = shift.summarize(lanes, np.array([[1, 1], [0, 2], [2, 0]]))
        np.testing.assert_allclose(out['corp']['whole']['1.0']['mean_weight']['paired95'], 1.)
        np.testing.assert_allclose(out['corp']['whole']['1.0']['ess_pct']['paired95'], 80.)
        self.assertAlmostEqual(out['runner']['whole']['1.0']['ess_pct']['mean'], 100.)


if __name__ == '__main__':
    unittest.main()
