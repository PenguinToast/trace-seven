"""Voluntary response boundaries and censored training diagnostics."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from paired_credit import advantage
from response_clock import Game, ORDINARY, RESPONSE, actor, ratio, streaks, truncated


class ResponseClock(unittest.TestCase):
    def setUp(self):
        self.menus = [(1, 2), (0, 1), (1, 3), (1, 1), (0, 2),
                      (0, 3), (1, 4), (1, 5), (1, 2), (0, 1)]
        self.game = Game(np.array([.25, .5, 0., -.25, .75]), 1, np.ones(5), *streaks(self.menus, 1))

    def test_forced_prompts_do_not_break_a_streak_or_create_a_reply(self):
        np.testing.assert_array_equal(self.game.gap, [1, 0, 2, 1, 0])
        np.testing.assert_array_equal(self.game.replied, [True, True, False, False, False])
        gap, replied = streaks(self.menus, 0)
        np.testing.assert_array_equal(gap, [1, 0])
        np.testing.assert_array_equal(replied, [True, True])
        with self.assertRaises(ValueError):
            streaks([(0, 0), (1, 3)], 1)

    def test_one_decay_per_transition_even_after_multiple_opponent_choices(self):
        np.testing.assert_array_equal(actor(self.game, ORDINARY),
                                      advantage(self.game.values, self.game.result).astype(np.float32))
        # Only the second transition crosses a pair of opposing prompts.
        want = [.25, -.5, -.25, 1., .25]
        for j, decay in reversed(list(enumerate((.9, .6, .9, .9)))):
            want[j] += decay * want[j+1]
        np.testing.assert_array_equal(actor(self.game, RESPONSE, .847),
                                      (np.array(want) * .847).astype(np.float32))

    def test_truncated_trace_cannot_use_the_winner_or_a_later_value(self):
        observed = truncated(self.game, RESPONSE, 2)
        np.testing.assert_allclose(observed, [.25-.9*.5, -.5-.6*.25, -.25+.9])
        np.testing.assert_allclose(truncated(self.game, (1., 1.), 2),
                                   self.game.values[2:] - self.game.values[:-2])
        np.testing.assert_array_equal(truncated(replace(self.game, result=-1), RESPONSE, 2), observed)
        changed = self.game.values.copy()
        changed[3:] = 0.
        self.assertEqual(truncated(replace(self.game, values=changed), RESPONSE, 2)[0], observed[0])
        self.assertEqual(truncated(self.game, RESPONSE, 5).size, 0)

    def test_paired_bootstrap_keeps_all_prompts_from_each_game_together(self):
        draws = np.array([[0, 0], [1, 1], [0, 1]])
        estimate = ratio(np.array([0, 0, 1]), np.array([3., 1., 0.]), np.array([3., 1., 1.]), draws)
        self.assertEqual(estimate['mean'], .8)
        np.testing.assert_allclose(estimate['paired95'], [.04, .99])


if __name__ == '__main__':
    unittest.main()
