"""Checks on the future policy labels, information boundary and matched scoring."""
import unittest

import numpy as np
import torch

import turn_policy_fit as fit
from turn_policy_targets import VOCAB, messages, windows


class TurnPolicyTest(unittest.TestCase):
    def test_current_action_skips_and_game_boundaries(self):
        game = np.array([0, 0, 0, 0, 0, 1, 1])
        turn = np.array([1, 1, 2, 2, 4, 1, 2])
        action = np.array([1., 2., 4., 8., 16., 32., 64.])[:, None]
        y = windows(game, turn, action)
        np.testing.assert_array_equal(y[..., 0], [
            [2, 12], [0, 12], [8, 0], [0, 0], [0, 0], [0, 64], [0, 0]])
        # The menu's own choice cannot be part of its follow-up.
        action[2] += 1024
        np.testing.assert_array_equal(windows(game, turn, action)[2:], y[2:])

    def test_correction_preserves_policy_mean_under_rounded_draws(self):
        # Eight equally likely intervals. CPU gives move 2 one extra
        # interval. Two distinct legal choices have the same kind.
        p = np.array([.25, .25, .5])
        cpu = np.array([0, 0, 1, 1, 2, 2, 2, 2])
        gpu = np.array([0, 0, 1, 1, 1, 2, 2, 2])
        actual, mass, corrected = messages(np.full(8, 3), np.tile(VOCAB[[0, 0, 1]], 8),
                                            np.tile(p, 8), gpu, cpu)
        np.testing.assert_array_equal(mass[:, :2], np.full((8, 2), .5))
        np.testing.assert_array_equal(corrected.mean(0), actual.mean(0))
        np.testing.assert_array_equal(corrected[4, :2], [1.5, -.5])
        with self.assertRaisesRegex(ValueError, 'behavior'):
            messages(np.array([2]), VOCAB[:2], np.array([1., 0.]), np.array([0]), np.array([1]))

    def test_fit_never_reads_test_outcomes(self):
        torch.set_num_threads(1)
        n = 12
        x = torch.zeros((n, 192+fit.menu.WIDTH))
        x[:, 0] = torch.linspace(-1., 1., n)
        mean = torch.zeros((n, 192))
        counts = np.arange(n*12, dtype=float).reshape(n, 2, 6)
        training = dict(x=x, mean=mean, two=x[:, 0].clone(), observed=counts, corrected=counts.copy())
        query = dict(x=x[-4:].view(2, 2, -1), mean=mean[-2:, None])
        args = training, query, np.arange(8), np.arange(2), 'corrected', 11
        a = fit.train(*args)
        training['two'][8:] = float('nan')
        for name in ('observed', 'corrected'):
            training[name][8:] = np.nan
        query['wins'] = np.full((5, 2), np.nan)
        b = fit.train(*args)
        for left, right in zip(a, b, strict=True):
            np.testing.assert_array_equal(left, right)
        reverse = fit.train(training, dict(query, x=query['x'].flip(1)), *args[2:])
        for left, right in zip(a, reverse, strict=True):
            np.testing.assert_allclose(left, -right, atol=1e-7)

    def test_turn_pairs_preserve_missing_and_last_click(self):
        from turn_policy_joint import endpoints
        events = np.array([[0, 0, 0, 0, 2, 1], [0, 0, 0, 1, 5, 2],
                           [0, 0, 0, 2, 7, 3], [0, 0, 1, 0, 15, 4],
                           [0, 0, 1, 1, 19, 8], [0, 1, 0, 0, 3, 17]])
        pairs = endpoints(events, 2)
        np.testing.assert_array_equal(pairs[0, 0], [[1, 2], [3, 4]])
        np.testing.assert_array_equal(pairs[0, 1], [[6, 0], [6, 0]])
        np.testing.assert_array_equal(pairs[1], 0)

    def test_disjoint_draws_isolate_coupling_from_marginals(self):
        from itertools import product
        from turn_policy_joint import score_terms
        # Enumerate the entire sampling distribution of five independent
        # continuations. A ends with the same move, B with its opposite.
        x = np.array(list(product([1, 2], repeat=5))).T
        coupled = np.stack([x, x, x, 3-x], -1).reshape(5, -1, 2, 2)
        target, repeated = score_terms(coupled)
        np.testing.assert_allclose(repeated.mean(0), [1., .25, 1., 1.])
        np.testing.assert_allclose(target.mean(0)[1, 1:3, 1:3], [[.5, -.5], [-.5, .5]])
        # A is independent, B constant. Joint distributions differ, but
        # even though each sample covariance is noisy, its squared signal is zero.
        xy = np.array(list(product(range(4), repeat=5))).T
        fixed = np.full_like(xy, 2)
        independent = np.stack([xy % 2+1, xy//2+1, fixed, fixed], -1).reshape(5, -1, 2, 2)
        _, noise = score_terms(independent)
        np.testing.assert_allclose(noise.mean(0), [.75, 0., 0., 0.], atol=1e-12)

    def test_calibration_uses_only_the_opposite_registration_half(self):
        from turn_policy_scale import calibrate
        g = np.repeat([0, 1], 4)
        x = np.ones((8, 2))
        y = x.copy()
        y[:4] *= .25
        y[4:] *= .50
        adjusted, scale = calibrate(g, x, y)
        self.assertEqual(scale, [.5, .25])
        y[4:] *= -1
        other, scale = calibrate(g, x, y)
        self.assertEqual(scale, [0., .25])
        np.testing.assert_array_equal(other[4:], adjusted[4:])

    def test_repeated_effect_and_resampling(self):
        from turn_policy_scale import measure
        # At any root only one suffix changes. The repeatable estimate
        # must be zero even though the empirical mean is positive.
        index = np.tile(np.arange(0, 12, 3), 4)
        pred = np.ones((len(index), 1))
        actual = np.zeros((5, *pred.shape))
        actual[0] = 1
        stats = measure(index, pred, actual)
        np.testing.assert_allclose(stats['signal'], 0.)
        np.testing.assert_allclose(stats['raw'], -.6)
        np.testing.assert_allclose(stats['adjusted'], .04)
        np.testing.assert_allclose(measure(index, pred*0., actual)['adjusted'], 0.)

    def test_absence_ties_seeds_and_comparison_signs(self):
        ids = np.tile(np.arange(3), 2)
        # Two absent and two eligible per registration. One B win and
        # four ties per eligible pair. Changing all should gain ten points.
        outcomes = np.zeros((5, 6))
        outcomes[0] = -1.
        changes = np.zeros((5, 6, 2, 6))
        kinds = np.tile(VOCAB[:2], (6, 1))
        forecasts = {name: [(np.zeros(6), np.zeros_like(changes[0])) for _ in fit.SEEDS]
                     for name in fit.ARMS}
        changes[..., 0] = 1
        forecasts['corrected'][0] = (-np.ones(6), np.zeros_like(changes[0]))
        for _, x in forecasts['corrected']:
            x[..., 0] = 1
        result = fit.summarize(ids, np.arange(3), outcomes, changes, kinds, forecasts)
        self.assertEqual(result['arms']['control']['switches'], 0)
        delta = result['comparisons']['corrected_minus_control']
        np.testing.assert_allclose(delta['wins_pp'], [10., 10., 10.])
        np.testing.assert_allclose(delta['counts_gain'], [[1.]*3, [1.]*3, [0.]*3, [0.]*3])


if __name__ == '__main__':
    unittest.main()
