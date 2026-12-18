"""Causal alignment of two forecast histories and the voluntary actor clock."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_baseline import estimate, features, score
from learning import Sequence, credit
from paired_credit import histories, fit, advantage, paired, compare, calibration


def game():
    return dict(win=0, rows=[
        [0, 2, .15, .5, .5],
        [1, 2, -.1, .7, .6],
        [0, 1, .2, 0., 1.],
        [0, 2, .4, .7, .6],
        [1, 2, .1, .3, .7],
        [1, 1, -.2, 0., 1.],
        [0, 3, .3, .4, .5],
    ])


class PairedForecastTest(unittest.TestCase):
    def test_clock_and_pre_action_evidence(self):
        corp, runner = histories(game())
        np.testing.assert_array_equal(corp.age, [0, 2, 1])
        np.testing.assert_array_equal(runner.age, [1, 1])
        np.testing.assert_allclose(corp.gap, [0., -.3, -.1])
        np.testing.assert_allclose(runner.gap, [-.05, -.5])
        changed = game()
        changed['rows'][5][2] = .6
        changed['win'] = 1
        other, _ = histories(changed)
        np.testing.assert_allclose(other.gap, [0., -.3, -.9])
        self.assertEqual(other.result, -1)
        for seat, g in enumerate((corp, runner)):
            rows = [r for r in game()['rows'] if r[0] == seat]
            seq = Sequence(rows, g.result, [(0., r[2], None) for r in rows])
            credit(seq, .8, .95)
            np.testing.assert_allclose(advantage(g.own, g.result),
                                       seq.advantages[[r[1] > 1 for r in rows]])

    def test_deal_uncertainty_does_not_count_prompts_as_independent_games(self):
        a = paired(np.array([1, 3]), np.array([1., 0.]))
        b = paired(np.array([10, 30]), np.array([10., 0.]))
        self.assertEqual(a['delta'], b['delta'])
        np.testing.assert_allclose(a['paired95'], b['paired95'], atol=1e-14)
        self.assertAlmostEqual(a['delta'], .25)
        self.assertGreater(a['paired95'][1], .95)
        with self.assertRaises(ValueError):
            paired(np.array([12]), np.array([0.]))

    def test_training_only_fit_and_bounded_predictions(self):
        corp, runner = histories(game())
        self.assertEqual(fit([corp]), 0.)
        self.assertEqual(fit([runner]), 1.)
        result = compare([corp, runner], 0.)
        self.assertEqual(result['brier']['all']['delta'], 0.)
        self.assertEqual(result['both']['logit_energy_ratio'], 1.)
        changed = game()
        changed['win'] = 1
        train = [corp, runner]
        valid = histories(changed)
        a, b = calibration(train, train), calibration(train, valid)
        for key in ('joint', 'own'):
            self.assertEqual(a[key], b[key])
        self.assertNotEqual(a['joint_brier'], b['joint_brier'])

    def test_policy_control_uses_only_another_deals_frozen_coefficients(self):
        train = histories(game())
        w = estimate(train)
        self.assertEqual(w['own'][2], 0.)
        np.testing.assert_array_equal(w['gap'][:2], [0., 0.])
        flipped = game()
        flipped['win'] = 1
        test = histories(flipped)
        for a, b in zip(train, test):
            np.testing.assert_array_equal(features(a), features(b))
        summary = score(train, test)
        np.testing.assert_array_equal(w['joint'], summary['joint']['coefficients'])
        # The score-weighted fit is orthogonal to every control on the fit sample.
        residual = sum(features(g).T @ (g.norm * (advantage(g.own, g.result) - features(g) @ w['joint']))
                       for g in train)
        np.testing.assert_allclose(residual, 0., atol=1e-13)

    def test_bad_forecasts_fail_closed(self):
        for j, value in enumerate((3, 0, np.nan, -1., 1.5)):
            malformed = game()
            malformed['rows'][0][j] = value
            with self.assertRaises(ValueError):
                histories(malformed)
