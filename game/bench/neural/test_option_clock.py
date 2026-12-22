"""E1300. Runner plan lifetimes, common draws and separate GAE horizons."""
from pathlib import Path
from random import Random
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_clock import Clock, credit


class OptionClockTest(unittest.TestCase):
    def test_skipped_rounds_reanchor_and_held_menus_consume_draws(self):
        rounds = [2, 2, 3, 3, 6, 7, 7, 8]
        starts = ([0, 1, 2, 3, 4, 5, 6, 7], [0, 2, 4, 5, 7], [0, 4, 7])
        rng = Random(1300)
        probs = np.array([.1, .2, .3, .4])
        logp = np.log(probs)
        choices = [int(np.searchsorted(probs.cumsum(), rng.random())) for _ in rounds]
        for duration, indices in enumerate(starts):
            clock = Clock(duration, 1300)
            for i, turn in enumerate(rounds):
                if i in indices:
                    selected = choices[i]
                expected = (selected, i in indices, logp[selected] if i in indices else 0.)
                self.assertEqual(clock.choose(turn, logp), expected)

    def test_bad_inputs_do_not_advance_clock(self):
        clock = Clock(2, 'game')
        logp = np.log(np.full(4, .25))
        for turn, invalid in ((0, logp), (1.5, logp), (8, logp[:3]), (9, logp*2), (1, logp*np.nan)):
            with self.assertRaises(ValueError):
                clock.choose(turn, invalid)
        self.assertEqual(clock.choose(2, logp), Clock(2, 'game').choose(2, logp))
        with self.assertRaises(ValueError):
            clock.choose(1, logp)

    def test_terminal_inside_plan_and_separate_clocks(self):
        # A new manager sample can pick the same plan. Non-boundary
        # manager predictions must not enter either recurrence.
        args = dict(turns=np.array([2, 2, 3, 4, 4]), options=np.full(5, 2),
                    boundaries=np.array([True, False, False, True, False]),
                    values=np.array([.25, -.5, .5, 0., -.25]), duration=2, result=1)
        row = credit(**args, manager_values=np.array([-.25, .8, -.2, .5, .2]))
        expected = dict(advantage=[.114, 1.08, .1, .75, 1.25], returns=[.364, .58, .6, .75, 1.],
                        manager_advantage=[1.15, 0., 0., .5, 0.], manager_returns=[.9, 0., 0., 1., 0.])
        changed = credit(**args, manager_values=np.array([-.25, 0., 0., .5, 0.]))
        self.assertEqual(row.keys(), expected.keys())
        for k, v in expected.items():
            self.assertEqual(row[k].dtype, np.float32)
            np.testing.assert_allclose(row[k], v)
            np.testing.assert_array_equal(row[k], changed[k])

    def test_loss_on_first_round_and_no_eligible_menus(self):
        row = credit([1, 1], [2, 3], [1, 1], [.25, .5], [.25, .5], -1, 0)
        np.testing.assert_allclose(row['advantage'], [-.95, -1.5])
        np.testing.assert_array_equal(row['manager_returns'], row['returns'])
        empty = credit([], [], [], [], [], -1, 1)
        self.assertEqual(empty.keys(), row.keys())
        for a in empty.values():
            self.assertEqual((a.shape, a.dtype), ((0,), np.float32))

    def test_reject_invalid_trajectories(self):
        args = dict(turns=[1, 2, 4], options=[3, 3, 1], boundaries=[1, 0, 1],
                    values=[0., 0., 0.], manager_values=[0., 0., 0.], result=-1, duration=2)
        for change in (dict(duration=3), dict(duration=True), dict(result=0), dict(result=True),
                       dict(turns=[2, 1, 4]), dict(turns=[0, 1, 4]), dict(boundaries=[0, 0, 1]),
                       dict(boundaries=[1, 1, 1]), dict(boundaries=[1, 0, 0]), dict(boundaries=[2, 0, 1]),
                       dict(options=[4, 4, 1]), dict(options=[3, 2, 1]), dict(values=[0., 0.]),
                       dict(manager_values=[[0., 0., 0.]]), dict(manager_values=[np.inf, 0., 0.])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                credit(**(args | change))


if __name__ == '__main__':
    unittest.main()
