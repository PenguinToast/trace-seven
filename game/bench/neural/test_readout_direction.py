"""Cross-lane validation of the E548 residual policy direction."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import readout_direction as probe


class ReadoutDirection(unittest.TestCase):
    def test_shift_only_moves_first_bootstrap_and_pads_at_terminal(self):
        arms = probe.credits([.1, .4, -.2], 1, 1)
        np.testing.assert_allclose(arms['ordinary'], [.588, .36, 1.2])
        np.testing.assert_allclose(arms['shift'], [.468, .6, 1.2])
        second = -.6 + .865 * 1.2
        np.testing.assert_allclose(arms['e513'], .847*np.array([.3+.865*second, second, 1.2]))
        last = probe.credits([.25], -1, 0)
        self.assertEqual(set(last), {'ordinary', 'shift'})
        np.testing.assert_array_equal(last['shift'], [-1.25])

    def test_terminal_reference_and_action_updates_are_seat_and_game_local(self):
        data = dict(game=np.array([4, 4, 2, 4]), seat=np.array([1, 0, 1, 1]),
                    z=np.array([1, -1, -1, 1]), v=np.array([.25, -.5, 0., .5]),
                    chosen=np.array([[1., 0.], [10., 10.], [0., 2.], [0., 1.]]))
        keys, sizes, names, sums = probe.vectors(data, 1)
        np.testing.assert_array_equal(keys, [2, 4])
        np.testing.assert_array_equal(sizes, [1, 2])
        np.testing.assert_allclose(sums[:, names.index('ordinary')], [[0., -2.], [.65, .5]])
        np.testing.assert_allclose(sums[:, names.index('shift')], [[0., -2.], [.75, .5]])
        np.testing.assert_allclose(sums[:, -1], [[0., -2.], [.75, .5]])
        data['z'][3] = -1
        with self.assertRaisesRegex(ValueError, 'Mixed seat outcomes'):
            probe.vectors(data, 1)

    def test_refit_with_paired_games_unit_gradients_and_choice_weighting(self):
        # Only training gradients vary between games. Without refitting, both
        # intervals collapse. Positive rescaling leaves a direction identical.
        def lane(start, size, gradients, terminal):
            x = np.array(gradients, dtype=float)
            return (np.arange(start, start+2), np.full(2, size), ('ordinary', 'shift'),
                    np.stack((x, 2*x, np.tile(terminal, (2, 1))), axis=1))
        a = lane(0, 1, [[1, 0], [0, 1]], [0, 1])
        b = lane(2, 2, [[0, 1], [0, 1]], [1, 0])
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            probe.crossfit([a, a])
        scores = probe.crossfit([a, b])['scores']
        ordinary = scores['ordinary']
        np.testing.assert_allclose(ordinary['test_lanes'], [1000, 500 / np.sqrt(2)])
        self.assertAlmostEqual(ordinary['mean'], 1000*(2+np.sqrt(2))/6)
        np.testing.assert_allclose(ordinary['paired95'], [1000/3, 2000/3])
        np.testing.assert_array_equal(scores['shift_minus_ordinary']['paired95'], [0., 0.])


if __name__ == '__main__':
    unittest.main()
