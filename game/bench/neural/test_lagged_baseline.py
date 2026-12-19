"""E564. Causal baseline, voluntary clock and game-level gradient statistics."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lagged_baseline import correction, sibling_game, summarize, terms, variance_sums
from update_transfer import FIELDS


class LaggedBaselineTest(unittest.TestCase):
    def test_expected_on_policy_gradient_is_unchanged_before_clipping(self):
        # A different terminal reward for every legal continuation is allowed.
        # The pre-action correction is identical across this particular menu.
        p = np.array([.1, .25, .65])
        score = np.eye(len(p)) - p
        v = np.array([-.25, .5])
        delta = correction(v)[-1]
        self.assertEqual(delta, .1875)
        credit = np.array([-1.5, -.75, .5])
        old = (p * credit) @ score
        new = (p * (credit + delta)) @ score
        np.testing.assert_allclose(new, old, atol=1e-15)
        # An action-dependent adjustment would fail this identity.
        self.assertGreater(np.linalg.norm((p*(credit + delta*credit)) @ score - old), .01)

    def test_no_future_term_or_cross_game_carry(self):
        v = np.array([.25, -.5, .75])
        np.testing.assert_array_equal(correction(v), [0., -.1875, .3125])
        np.testing.assert_array_equal(correction(v[:2]), correction(v)[:2])
        np.testing.assert_array_equal(correction(v[2:]), [0.])
        for outcome in (1, -1):
            _, arms = terms(v, outcome, np.ones(3))
            np.testing.assert_allclose(arms[1]-arms[0], correction(v), atol=1e-7)
        with self.assertRaises(ValueError):
            correction([0., np.nan])

    def test_other_seat_and_forced_steps_do_not_replace_the_lag(self):
        rows = np.zeros((4, len(FIELDS)))
        rows[:, 1] = [1, 0, 1, 1]
        rows[:, 2] = [2, 4, 1, 3]
        rows[:, 3] = [2, 2, 6, 6]
        rows[:, 4] = [-1, 1, -1, -1]
        rows[:, 5] = [.25, -.9, -.75, .5]
        rows[:, 6] = [.5, .2, 1., .25]
        rows[:, 8] = [2., 11., -9., 1.]
        actual = sibling_game(rows, 1)
        # Ordinary .8 actor return at first choice is .5 + .8*(-1-.5).
        old = np.array([-.95, -1.5])
        new = old + [0., .0625]
        energy = np.array([.5**2, .75**2])
        np.testing.assert_allclose(actual, [2, 0, old**2 @ energy, new**2 @ energy,
                                            old @ [2., 1.], new @ [2., 1.]], rtol=1e-6)
        np.testing.assert_array_equal(sibling_game(rows, 0)[[0, 1]], [1, 0])

    def test_bootstrap_recomputes_center_within_each_lane(self):
        rng = np.random.default_rng(8)
        vectors = rng.normal(size=(8, 2, 4))
        counts = rng.multinomial(8, np.full(8, 1/8), size=12)
        expected = []
        for row in counts:
            sample = np.repeat(vectors, row, axis=0)
            expected.append(((sample - sample.mean(0))**2).sum((0, 2)))
        np.testing.assert_allclose(variance_sums(vectors, counts), expected)
        # Different offsets per lane and arm cannot change within-lane variances.
        vectors[:, 1] = vectors[:, 0] * .5
        lanes = np.stack([vectors, vectors + np.array([[10.], [-20.]])])
        stats = np.ones((2, 8, 4))
        result = summarize(stats, lanes, draws=32)['game_variance_percent']
        np.testing.assert_allclose([result['mean'], *result['paired95'], *result['lanes']], -75.)


if __name__ == '__main__':
    unittest.main()
