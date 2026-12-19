"""E555 tests on synthetic voluntary trajectories and softmax menus."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from phase_signal import FIELDS, LOWER, N, OWN, SELECTED, SIBLING, UPPER, bootstrap, calibration, game, summarize


class PhaseSignalTest(unittest.TestCase):
    def test_credit_keeps_chronology_through_phase_changes_and_ignores_forced_moves(self):
        rows = np.zeros((5, len(FIELDS)))
        rows[:, 1] = [1, 0, 1, 1, 1]
        rows[:, 2] = [2, 3, 1, 4, 2]
        rows[:, 3] = [2, 2, 2, 6, 1]
        rows[:, 4] = [-1, 1, -1, -1, -1]
        rows[:, 5] = [.2, .3, .75, .1, 0.]
        rows[:, 6] = [.5, .2, 1., .25, .8]
        rows[:, 7] = [1., 12., 13., 2., -1.]
        rows[:, 8] = -rows[:, 7]
        terms = game(rows, 1)
        a = np.array([.1-.2+.8*(-.1-.8), -.1-.8, -1.], dtype=np.float32).astype(float)
        np.testing.assert_array_equal(terms[:, N], [1, 1, 1])
        np.testing.assert_allclose(terms[:, OWN], a*[1., 2., -1.])
        np.testing.assert_allclose(terms[:, SIBLING], -terms[:, OWN])
        np.testing.assert_allclose(terms[:, SELECTED], (a*[.5, .75, .2])**2)
        np.testing.assert_array_equal(game(rows, 0)[:, N], [1, 0, 0])

    def test_full_menu_bounds_and_static_energy_normalization(self):
        rows = np.zeros((3, len(FIELDS)))
        rows[:, 2] = [3, 2, 4]
        rows[:, 3] = [2, 6, 4]
        rows[:, 4] = 1.
        rows[:, 6] = [.5, .5, .9]
        rows[:, 8] = [3., -2., 1.]
        terms = game(rows, 0)
        a = np.array([.64, .8, 1.], dtype=np.float32).astype(float)
        small = [[.5, .25, .25], [.5, .5], [.9, 1/30, 1/30, 1/30]]
        big = [[.5, .5, 0.], [.5, .5], [.9, .1, 0., 0.]]

        def energy(menus):
            return a**2 * [(1-p[0])**2 + np.dot(p[1:], p[1:]) for p in menus]

        np.testing.assert_allclose(terms[:, LOWER], energy(small))
        np.testing.assert_allclose(terms[:, UPPER], energy(big))
        static = calibration(terms)
        samples = np.stack([terms, terms, 2*terms])
        out = summarize(samples, static)
        self.assertAlmostEqual(out['mean']['mean_weight'], 1.)
        self.assertAlmostEqual(out['selected_rms']['selected_rms_ratio'], 1.)
        d = static['selected_rms']
        weights = np.array([2, 1, 1])/d
        expected = [np.sqrt(np.average(weights**2, weights=energy(menus))) for menus in
                    ([small[0], *big[1:]], [big[0], *small[1:]])]
        np.testing.assert_allclose(out['selected_rms']['menu_rms_ratio_bounds'], expected)
        paired = out['selected_rms']['sibling']
        delta = 1000*np.mean(a*(weights-1)*rows[:, 8])
        np.testing.assert_allclose(paired['paired95'], [delta, delta])
        moved = samples.copy()
        moved[:, 0] *= 3
        shifted = summarize(moved, static)['selected_rms']
        self.assertEqual(shifted['denominator'], d)
        self.assertGreater(shifted['selected_rms_ratio'], 1.)

    def test_bootstrap_pairs_seats_and_keeps_lane_sizes(self):
        # A lane marker in the last column should survive every resample.
        lanes = np.array([[[1., -1., 1.], [2., -2., 1.]], [[3., -3., 10.], [4., -4., 10.]]])
        samples = bootstrap(lanes, np.random.default_rng(1), 100)
        np.testing.assert_array_equal(samples[0], [10., -10., 22.])
        np.testing.assert_array_equal(samples[:, 0], -samples[:, 1])
        np.testing.assert_array_equal(samples[:, 2], 22.)
        self.assertGreater(np.ptp(samples[:, 0]), 0.)


if __name__ == '__main__':
    unittest.main()
