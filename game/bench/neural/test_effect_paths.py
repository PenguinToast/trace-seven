"""Short fork effects use the acting seat's causal states and both independent draws."""
from io import BytesIO
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import effect_paths as paths


def row(seat, moves, resource):
    # Put distinctive garbage in the unused columns and the training label tail.
    wire = np.full(52+33+36*moves, 1234, dtype='<i2')
    wire[:5] = 1, moves, -1, 0, seat
    wire[4+np.array(paths.FEATURES)] = resource
    return wire.tobytes()


class EffectPaths(unittest.TestCase):
    def test_forced_next_row_and_voluntary_depths_count_different_events(self):
        track = paths.PathTargets(dict(seat='runner', index=2))
        events = [(1, 2, 98), (0, 2, 99), (1, 2, 10), (0, 3, 90), (1, 1, 11),
                  (1, 3, 12), (0, 1, 91), (1, 1, 13), (1, 2, 14), (1, 5, 15),
                  (1, 3, 16), (0, 2, 92), (1, 1, 17)]
        for i, args in enumerate(events):
            track.step(i, row(*args))
        states, cost, reached, valid = track.finish(len(events))
        self.assertTrue(valid)
        self.assertEqual(reached, 4)
        # At depth eight pad from the fourth voluntary state, never a later
        # forced state. Pay for every intervening encoded row, both seats.
        expected = np.array([10, 11, 12, 14, 16, 16])
        np.testing.assert_array_equal(states, np.repeat(expected[:, None], len(paths.FEATURES), axis=1))
        np.testing.assert_array_equal(cost, [3, 6, 8, 10])

    def test_terminal_forks_never_invent_a_future_target_or_inference(self):
        for suffix, valid, future in [([], False, 6), ([(1, 2, 90)], False, 6),
                                      ([(0, 1, 8), (0, 1, 9), (1, 3, 90)], True, 8)]:
            with self.subTest(suffix=suffix):
                track = paths.PathTargets(dict(seat='corp', index=0))
                track.step(0, row(0, 2, 6))
                for i, args in enumerate(suffix, 1):
                    track.step(i, row(*args))
                states, cost, reached, seen = track.finish(1+len(suffix))
                self.assertEqual((reached, seen), (0, valid))
                np.testing.assert_array_equal(states[0], 6)
                np.testing.assert_array_equal(states[1:], future)
                np.testing.assert_array_equal(cost, [len(suffix)]*4)

    def test_cost_of_branching_depends_on_which_move_was_sampled(self):
        # Move 0 takes 1 or 3 rows. Move 1 takes 4 or 8. A second
        # continuation costs the length of the move *not* sampled.
        cache = BytesIO()
        np.savez(cache, source=paths.credit.PIN, features=paths.FEATURES,
                 states=np.zeros((2, 4, 6, len(paths.FEATURES))),
                 cost=np.tile(np.array([1, 4, 3, 8])[:, None]*np.array(paths.DEPTHS), (2, 1, 1)),
                 reached=np.full((2, 4), 8), valid=np.ones((2, 4), dtype=bool))
        rows = [('pair', 'corp', .25), ('pair', 'runner', .75)]
        with patch.object(paths, 'checked', return_value=cache.getvalue()), \
                patch.object(paths.credit, 'records', return_value=rows):
            result = paths.report()
        for side, both, favorite in [('corp', 5., .5), ('runner', 3., 1.5)]:
            np.testing.assert_allclose(result[side]['extra_both'], both*np.array(paths.DEPTHS))
            np.testing.assert_allclose(result[side]['extra_favorite'], favorite*np.array(paths.DEPTHS))

    def test_persistent_gap_on_matched_roots_and_opposite_draw_cancellation(self):
        # Root A gains the same effect in both draws. B starts with a
        # persistent gap but the second draw later reverses it. C ends
        # early in one branch. D lacks even the next same-seat row.
        states = np.full((4, 4, 6, len(paths.FEATURES)), 5)
        states[0, 1::2, 3:, 0] += 1
        states[1, 1::2, 1:, 0] += 1
        states[1, 3, 3:, 0] -= 2
        states[2:, 1::2, 3:, 0] += 1
        reached = np.array([[8]*4, [4]*4, [1, 4, 4, 4], [0, 8, 8, 8]])
        weights = np.array([[1, 0, 1, 2], [1, 2, 1, 0]])
        result = paths.score(states, reached, reached > 0, weights)
        unit = np.arcsinh(1.)**2
        self.assertEqual([result[k]['reached'] for k in paths.NAMES], [3, 3, 2, 2, 1])
        self.assertAlmostEqual(result['encoded']['signal'], unit/2)
        two = result['two']
        self.assertEqual((two['changed'], two['retained'], two['new']), (2, 2, 1))
        self.assertAlmostEqual(two['energy'], unit)
        self.assertAlmostEqual(two['signal'], 0.)
        self.assertAlmostEqual(two['new_signal'], unit/2)
        self.assertAlmostEqual(two['gain'], -unit/2)
        self.assertAlmostEqual(two['last_seen_gain'], 0.)
        np.testing.assert_allclose(two['paired95'], [-.95*unit, .95*unit])
        self.assertEqual(result['eight']['retained'], 1)
        self.assertAlmostEqual(result['eight']['gain'], unit)

    def test_mismatched_intervention_cannot_create_a_spurious_effect(self):
        track = paths.PathTargets(dict(seat='runner', index=0))
        for args in [(0, 2, 9), (1, 1, 9), (1, 3, 9)]:
            with self.assertRaisesRegex(ValueError, 'intervention'):
                track.step(0, row(*args))
        states = np.zeros((1, 4, 6, len(paths.FEATURES)))
        states[0, 3, 0, 0] = 1
        with self.assertRaisesRegex(ValueError, 'branch'):
            paths.score(states, np.full((1, 4), 8), np.ones((1, 4), dtype=bool), np.ones((1, 1)))


if __name__ == '__main__':
    unittest.main()
