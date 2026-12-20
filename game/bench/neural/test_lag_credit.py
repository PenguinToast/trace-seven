"""Small chronological examples for E779's joint and seat likelihoods."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lag_credit as lag
from test_seat_shift import row


class LagCredit(unittest.TestCase):
    def test_both_policies_change_through_opposing_moves_and_terminal_tail(self):
        def choice(side, ratio):
            return row(side, [.25, .75], [.25*ratio, 1-.25*ratio])

        rows = np.array([choice(1, 2), choice(0, .5), row(0, [1.], [1.]), choice(1, 2),
                         choice(0, 2), choice(1, .5), choice(1, .5)])
        joint, corp = lag.game(rows, 0)
        other, runner = lag.game(rows, 1)
        np.testing.assert_array_equal(joint, other)
        # Corp intervals [.5*2, 2*.5*.5] omit the opening Runner choice.
        # Runner intervals [2*.5, 2*2, .5, .5] include both Corp actions.
        for data, expected in [(joint, [6, 6, 1., .125, .125]),
                               (corp, [2, 5, .5, .125, .5]),
                               (runner, [4, 6, 1., .125, .25])]:
            np.testing.assert_allclose([data[0, lag.COUNT], *data[-1, [lag.SPAN, lag.W, lag.STEP, lag.SEGMENT]]],
                                       expected)
        rows[2, lag.OTHER] = .1
        with self.assertRaises(ValueError):
            lag.game(rows, 0)

    def test_prefix_cuts_after_whole_intervals_and_keeps_short_games(self):
        logs = np.log([.5, 2.]*16 + [2.])
        result = lag.paths(logs, np.arange(0, 33, 2))
        np.testing.assert_array_equal(result[1:, lag.SPAN], [32, 33, 33, 33])
        np.testing.assert_allclose(result[1:, lag.W], [1., 2., 2., 2.])
        np.testing.assert_allclose(result[1:, lag.STEP], .5**16)
        np.testing.assert_allclose(result[1:, lag.SEGMENT], 1.)
        for start in ([-1], [0, 0], [4, 3], [33]):
            with self.assertRaises(ValueError):
                lag.paths(logs, np.array(start))

    def test_ess_pools_raw_weights_and_preserves_registration_pairing(self):
        games = [lag.paths(np.log([.5]), np.array([0])),
                 lag.paths(np.log([2., .5]), np.array([0, 1]))]
        arms = np.array([games, games[::-1]])
        draws = np.array([[2, 0], [0, 2]])
        report = lag.summarize(arms, draws)
        self.assertAlmostEqual(report['single']['ess_fraction'], 2/3)
        self.assertAlmostEqual(report['whole']['ess_fraction'], .9)
        self.assertEqual(report['whole']['count'], 4)
        games[1] = lag.paths(np.log([2., .5]), np.array([0]))
        paired = lag.summarize(np.array([games, games[::-1]]), draws)
        np.testing.assert_allclose(paired['whole']['paired95'], [.25, .25])


if __name__ == '__main__':
    unittest.main()
