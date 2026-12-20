"""Check that bounded corrections respect the two independent seat clocks."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lag_trace import trace
from learning import Sequence, credit


class LagTrace(unittest.TestCase):
    def test_on_policy_keeps_exact_actor_and_critic_targets_in_both_seats(self):
        rng = np.random.default_rng(781)
        seat = rng.integers(2, size=500)
        voluntary = rng.random(len(seat)) > .4
        values = rng.uniform(-1, 1, len(seat))
        for side, win in ((0, 1), (1, -1)):
            use = seat == side
            seq = Sequence([(0, 2 if active else 1) for active in voluntary[use]], win,
                           [(None, v, None) for v in values[use]])
            credit(seq, .8, .95)
            a, v = trace(seat, voluntary, values, np.zeros_like(values), side, win)
            np.testing.assert_array_equal(a, seq.advantages)
            np.testing.assert_array_equal(v, seq.returns)

    def test_clip_after_intervening_choices_and_retain_forced_suffix(self):
        seat = np.array([1, 0, 1, 0, 1, 0, 1])
        active = np.array([1, 1, 1, 0, 1, 1, 1], dtype=bool)
        values = np.zeros(len(seat))
        # The opening opponent choice precedes all our decisions.
        # The last opposing half-ratio belongs to the last Corp decision.
        ratios = np.log([.01, 2., 1., 1., .5, 1., .5])
        args = seat, active, values, ratios, 0, 1
        a, v = trace(*args)
        np.testing.assert_allclose(a, [.4, .2, .5])
        np.testing.assert_allclose(v, [.475, .2375, .5])
        b, w = trace(*args, per_move=True)
        np.testing.assert_allclose(b, [.2, .2, .5])
        np.testing.assert_allclose(w, [.2375, .2375, .5])
        ratios[3] = .1
        with self.assertRaisesRegex(ValueError, 'joint trajectory'):
            trace(*args)

    def test_forced_history_sees_remaining_opponent_likelihood(self):
        seat = np.array([1, 0, 1, 0])
        active = np.array([False, True, False, True])
        a, v = trace(seat, active, np.array([.5, -.3, -.25, 0.]), np.log([1., .5, 1., .5]), 1, -1)
        np.testing.assert_allclose(a, [-.375, -.375])
        np.testing.assert_allclose(v, [.125, -.625])


if __name__ == '__main__':
    unittest.main()
