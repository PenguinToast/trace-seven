"""Whole-game covariance must be refit with each bootstrap training sample."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import game_covariance as probe
import readout_direction as base


class GameCovariance(unittest.TestCase):
    def test_small_solve_matches_repeated_game_covariance_in_feature_space(self):
        rng = np.random.default_rng(45)
        # More coordinates than games. Both raw sample covariances are singular.
        g = rng.normal(size=(5, 13))
        weights = np.array([[1, 1, 1, 1, 1], [2, 0, 1, 2, 0]])
        actual = probe.directions(g, weights)
        for i, row in enumerate(weights):
            repeated = np.repeat(g, row, axis=0)
            mean = repeated.mean(0)
            cov = np.cov(repeated, rowvar=False)
            c = .5*cov+.5*np.eye(len(mean))*np.trace(cov)/len(mean)
            adjusted = np.linalg.solve(c, mean)
            expected = np.stack((mean, adjusted))
            expected /= np.linalg.norm(expected, axis=1, keepdims=True)
            np.testing.assert_allclose(actual[i], expected, atol=1e-12)
        np.testing.assert_allclose(probe.directions(g*7., weights), actual, atol=1e-12)

    def test_disjoint_lanes_match_ordinary_reference_and_rescore_only_other_fold(self):
        def lane(first, offset):
            keys = np.arange(first, first+12)
            sizes = 1+keys % 5
            g = np.column_stack((np.linspace(-1, 3, 12), np.ones(12)*offset))
            terminal = np.tile([0., 1.], (12, 1))
            return keys, sizes, ('ordinary',), np.stack((g, terminal), axis=1)

        a, b = lane(0, 1.), lane(12, 2.)
        out = probe.crossfit([a, b], draws=200)
        ref = base.crossfit([a, b], draws=200)['scores']['ordinary']
        for key in ref:
            np.testing.assert_allclose(out['ordinary'][key], ref[key])
        self.assertGreater(out['difference']['mean'], 0.)
        self.assertGreater(np.ptp(out['difference']['paired95']), 0.)
        # Changing training gradients in A must affect only predictions on B.
        a[3][:, 0, 0] *= 3.
        changed = probe.crossfit([a, b], draws=200)
        for arm in ('ordinary', 'preconditioned'):
            self.assertEqual(changed[arm]['test_lanes'][0], out[arm]['test_lanes'][0])
            self.assertNotEqual(changed[arm]['test_lanes'][1], out[arm]['test_lanes'][1])
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            probe.crossfit([a, a])
        a[0][1] = a[0][0]
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            probe.crossfit([a, b])

    def test_zero_mean_or_variance_and_invalid_multiplicities_fail(self):
        with self.assertRaisesRegex(ValueError, 'Undefined'):
            probe.directions([[1, 1], [-1, -1]], [[1, 1]])
        with self.assertRaisesRegex(ValueError, 'Degenerate'):
            probe.directions([[.1, .2], [1., 1.], [2., 1.]], [[3, 0, 0]])
        for bad in ([[1, 0]], [[-1, 3]], [[.5, 1.5]]):
            with self.assertRaises(ValueError):
                probe.directions(np.eye(2), bad)

    def test_trial_gate_requires_both_signs_and_positive_paired_lower_bound(self):
        def eligible(score=(2., 3.), gain=(1., 1.), lower=.1):
            return probe.eligible(dict(test_lanes=score), dict(test_lanes=gain, paired95=[lower, 3.]))

        self.assertTrue(eligible())
        self.assertFalse(eligible(score=(-1., 3.)))
        self.assertFalse(eligible(gain=(1., 0.)))
        self.assertFalse(eligible(lower=0.))


if __name__ == '__main__':
    unittest.main()
