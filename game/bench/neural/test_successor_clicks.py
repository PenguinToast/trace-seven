"""Validate click-gated backups and real turn boundaries."""
import unittest

import numpy as np

import successor_clicks as s


class ClickTests(unittest.TestCase):
    def test_observable_clock(self):
        state = np.zeros((4, s.base.menu.STATE))
        j = s.base.menu.capture.STATES.index(14)
        state[:, j] = np.arcsinh([1, 4, 7, 2])
        np.testing.assert_array_equal(s.clocks(state), [0, 3, 3, 1])
        for bad in (0, 1.5):
            state[0, j] = np.arcsinh(bad)
            with self.assertRaises(ValueError):
                s.clocks(state)

    def test_replenishing_clicks_does_not_imply_a_new_turn(self):
        # The action determines a future clock with an associated payoff.
        # Both jumps from three clicks occur this turn. The identical jumps
        # from two clicks cross a turn. No reward arrives at the first menu.
        episodes = np.array([(2, 1, 3), (2, -1, 0), (1, 1, 3), (1, -1, 0)]*20)
        start, sign, dest = episodes.T
        n = len(start)
        game = np.repeat(np.arange(n), 2)
        clock = np.column_stack((start, dest)).ravel()
        turn = np.column_stack((np.ones(n, dtype=int), 1+(start == 1))).ravel()
        action = np.column_stack((sign, np.zeros(n))).reshape(-1, 1)
        w = s.solve(np.ones_like(action), action, game, turn, np.repeat(sign, 2), clock, 7)
        np.testing.assert_allclose(w[[1, 2], 0, 0], 0., atol=1e-12)
        self.assertAlmostEqual(w[1, 0, 2], 0.)
        self.assertGreater(w[2, 0, 2], .9)
        self.assertGreater(w[[1, 2], 0, 3].min(), .9)


if __name__ == '__main__':
    unittest.main()
