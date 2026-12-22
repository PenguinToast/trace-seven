"""E1296. Offline branch comparisons must not reward missing states or in-sample outcomes."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import delayed_value as diagnostic


class DelayedValueTest(unittest.TestCase):
    def test_changing_future_winner_affects_only_already_terminal_observations(self):
        states = np.ones((2, 2, 3, 14), dtype=np.int16)
        seen = np.ones((2, 2, 3), bool)
        seen[0, 1, 1:] = False
        seen[1] = False
        states[~seen] = 0
        ended = ~seen
        ended[1] = False
        wins = np.array([[1, 0], [0, 0]])
        active, keep, x = diagnostic.evidence(states, seen, ended, wins)
        np.testing.assert_array_equal(active, [True, False])
        self.assertFalse(x[1].any() or x[0, 0].any() or x[0, 1:, :14].any())
        np.testing.assert_array_equal(keep[0], [True, False, False])
        np.testing.assert_array_equal(x[0, 1, -2:], [-1., 1.])
        swap = diagnostic.evidence(states[:, ::-1], seen[:, ::-1], ended[:, ::-1], wins[:, ::-1])
        np.testing.assert_array_equal(swap[-1], -x)
        wins[0] = [0, 1]
        changed = diagnostic.evidence(states, seen, ended, wins)[-1]
        np.testing.assert_array_equal(changed[:, 0], x[:, 0])
        self.assertEqual(changed[0, 1, -1], -1.)

    def test_one_horizon_cannot_read_a_later_board_or_held_outcomes(self):
        rng = np.random.default_rng(1296)
        train = np.arange(12) < 8
        x = rng.normal(size=(12, 3, 16))
        y = rng.integers(2, size=(2, 8, 2))
        first = diagnostic.forecasts(train, ~train, x, y)
        x[:, 2] = rng.normal(size=(12, 16))
        later = diagnostic.forecasts(train, ~train, x, y)
        for name in ('immediate', 'one'):
            np.testing.assert_array_equal(first[name], later[name])
        with self.assertRaises(ValueError):
            diagnostic.forecasts(train, ~train, x, np.zeros((2, 12, 2)))

    def test_draws_are_scored_separately_and_all_games_count(self):
        pair = diagnostic.Paired(np.tile(np.arange(0, 430, 3), 4), np.repeat(np.arange(4), 144))
        active = np.arange(576) % 2 == 1
        observed = np.zeros((2, 576, 2))
        observed[:, ~active] = 1.
        observed[0, active, 0], observed[1, active, 1] = 1., 1.
        pred = {name: np.zeros(576) for name in diagnostic.WINDOWS}
        pred['two'][active] = -1.
        row = diagnostic.score(pair, active, active, pred, observed)
        self.assertEqual(row['scheduled'], 1152)
        self.assertEqual(row['scores']['two']['wins'], row['a'])
        self.assertEqual(row['scores']['two']['by_draw'], [288, 576])
        self.assertEqual(row['scores']['two']['gain']['mean'], -1.)
        self.assertEqual(row['scores']['one']['switches'], 0)


if __name__ == '__main__':
    unittest.main()
