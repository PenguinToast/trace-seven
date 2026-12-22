"""Information boundaries and paired score accounting in E1496."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from plan_reliability import N, effects, fitting, policies, value_gap


class PlanReliability(unittest.TestCase):
    def test_leave_out_both_policies_all_draws_and_hard(self):
        rng = np.random.default_rng(1496)
        gaps = rng.uniform(-1., 1., (2, 2, 3, N, 2, 4))
        usable = np.ones(gaps.shape[:-2], dtype=bool)
        usable[1, 0, 1, 42] = False
        fit, samples = fitting(gaps, usable, 9, 1)
        self.assertEqual(samples, 8*(N-1)-1)
        # Direct estimate uses the opposite world AND the opposite Corp stream.
        valid = usable.copy()
        valid[:, :, 2] = False
        valid[..., 9] = False
        first, late = np.moveaxis(gaps[valid], 1, 0)
        x = np.column_stack((first.ravel(), (late-first).ravel()))
        y = late[:, ::-1].ravel()
        np.testing.assert_allclose(fit[0], np.linalg.lstsq(x, y, rcond=None)[0])
        # Changing the permutation seed must not change the real fit.
        np.testing.assert_allclose(fit[0], fitting(gaps, usable, 9, 2)[0][0])
        self.assertGreater(np.ptp(fit[1:, 1]), .001)
        gaps[~valid] = np.nan
        np.testing.assert_array_equal(fitting(gaps, usable, 9, 1)[0], fit)

    def test_identical_scenarios_preserve_first_and_shuffle_later_effect(self):
        rng = np.random.default_rng(2026)
        gaps = np.repeat(rng.normal(size=(2, 2, 3, N, 2, 1)), 4, axis=-1)
        usable = np.ones(gaps.shape[:-2], dtype=bool)
        fits, _ = fitting(gaps, usable, 17, 1496)
        np.testing.assert_allclose(fits[0], [1., 1.])
        # Make the late score equal to the first plus an independent increment.
        # With that term scrambled, the predictive first score must remain.
        gaps[..., 1, :] += gaps[..., 0, :]
        fits, _ = fitting(gaps, usable, 17, 1496)
        np.testing.assert_allclose(fits[0], [1., 1.])
        self.assertLess(abs(fits[1:, 0].mean()-1), .1)
        self.assertLess(abs(fits[1:, 1].mean()), .1)

    def test_rank_after_averaging_and_preserve_missing_cases(self):
        gaps = np.zeros((3, 2, 4))
        gaps[0, 0] = .25
        gaps[0, 1] = [-1, .1, .1, .1]
        gaps[1] = -gaps[0]
        fits = np.tile([[1., 0.], [1., 1.], [1., 0.]], (3, 1, 1))
        picks = policies(gaps, fits)
        np.testing.assert_array_equal(picks['learned'], [1., 0., .5])
        np.testing.assert_array_equal(picks['two'], [0., 1., .5])
        np.testing.assert_array_equal(picks['shuffled'], [.5, .5, .5])

    def test_distinct_cut_control_and_shared_cap_cancellation(self):
        picks = dict(coin=np.array([.5]), learned=np.ones(1), two=np.ones(1),
                     one=np.zeros(1), shuffled=np.array([.25]))
        wins = np.array([[[0., 1.]], [[1., 0.]]])
        values = dict(effects(picks, wins, 1-wins))
        self.assertEqual(values['learned'][0].item(), .5)
        self.assertEqual(values['learned_cut'][0].item(), -.5)
        self.assertEqual(values['learned_extra'][1], [0., 100.])
        self.assertEqual(values['learned_vs_two'][1], [0., 0.])

    def test_terminal_after_first_round_does_not_rewrite_first_value(self):
        pair = [dict(one=dict(value=.25), end=dict(kind='terminal', winner='corp')),
                dict(end=dict(kind='terminal', winner='runner'))]
        self.assertEqual(value_gap(pair, 'one'), .75)
        self.assertEqual(value_gap(pair, 'two'), 2.)


if __name__ == '__main__':
    unittest.main()
