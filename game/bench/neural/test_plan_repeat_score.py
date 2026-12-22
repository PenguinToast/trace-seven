"""E1264. Check distinct-draw moments and registration-level pairing."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_repeat_score as score


class Repeated(unittest.TestCase):
    def setUp(self):
        self.index = np.tile(np.arange(0, 430, 3), 4)
        self.slot = np.repeat(np.arange(4), 144)
        self.pair = score.original.Paired(self.index, self.slot)
        self.valid = np.ones(576, bool)

    def test_cross_terms_and_new_outcomes_only(self):
        x = np.ones((3, 576, 3))
        x[:, :, 1] = np.array([1., -1., 0.])[:, None]
        x[:, :, 2] = 0.
        baseline = np.tile([1., 0., 0.], (576, 1))
        both = np.tile([1., -.5, 0.], (576, 1))
        result = score.horizon(self.pair, self.valid, x, baseline, both)
        self.assertAlmostEqual(result['signal']['mean'], 2/3)
        self.assertAlmostEqual(result['total']['mean'], 5/3)
        self.assertAlmostEqual(result['repeatable_fraction']['mean'], .4)
        new = result['new']
        self.assertEqual(new['zero']['mean'], 1.5)
        self.assertEqual(new['gain']['interval95'], [.25, .25])
        self.assertAlmostEqual(new['fraction_explained']['incremental']['mean'], 3/8)
        # The noise draw in the original sample can change the repeatability
        # estimate. It must never change either new error or their contrast.
        x[0, :, 1] = 30.
        changed = score.horizon(self.pair, self.valid, x, baseline, both)
        self.assertLess(changed['signal']['mean'], 0)
        self.assertIsNone(changed['new']['fraction_explained']['incremental'])
        for key in ('zero', 'kind', 'extended', 'gain'):
            self.assertEqual(new[key], changed['new'][key])

    def test_both_proposals_are_excluded_from_predictions_and_outcomes(self):
        kinds = np.tile([1, 2], (576, 1))
        baseline = np.tile([0., 9., 13., 2.], (576, 1))
        full = np.tile([0., 1., 2., 1.], (576, 1))
        x = np.repeat(full[None], 3, axis=0)
        result = score.horizon(self.pair, self.valid, x, baseline, full, exclude=kinds)
        self.assertEqual(result['signal']['mean'], 1.)
        self.assertEqual(result['new']['gain']['mean'], 1.)
        x[:, :, 3] = 0.
        self.assertIsNone(score.horizon(self.pair, self.valid, x, baseline, full,
                                        exclude=kinds)['repeatable_fraction'])
        with self.assertRaisesRegex(ValueError, 'three draws'):
            score.moments(x[:2])

    def test_keep_all_siblings_and_suffixes_together_and_count_absent_roots(self):
        wins = np.zeros((2, 576, 2), np.uint8)
        wins[:, self.slot % 2 == 0, 1] = 1
        wins[:, self.slot % 2 == 1, 0] = 1
        scores = dict(plan=-np.ones(576), terminal=np.zeros(576))
        result = score.play(self.pair, self.valid, wins, scores)
        self.assertEqual(result['n'], 1152)
        self.assertEqual(result['plan_minus_terminal']['interval95'], [0., 0.])
        self.assertEqual(result['heads']['plan']['lost'], 576)
        self.assertEqual(result['heads']['terminal']['switches'], 0)
        self.valid[0] = False
        with self.assertRaisesRegex(ValueError, 'outcomes'):
            score.play(self.pair, self.valid, wins, scores)
        wins[0] = 0
        wins[1, 0, 1] = 0
        result = score.play(self.pair, self.valid, wins, scores)
        self.assertEqual(result['heads']['plan']['switches'], 575)
        self.assertEqual(result['heads']['plan']['by_draw'], [0, 287])
        self.assertAlmostEqual(result['heads']['plan']['vs_favorite']['mean'], -100/1152)

    def test_terminal_signal_uses_signed_differences_on_eligible_roots(self):
        wins = np.ones((3, 576, 2), np.uint8)
        wins[0, :, 0] = 0
        wins[1, :, 1] = 0
        gap = wins[:, :, 0].astype(float) - wins[:, :, 1]
        self.valid[0] = False
        gap[:, 0] = 0
        result = score.repeatability(self.pair, self.valid, *score.moments(gap[:, :, None]))
        self.assertEqual(result['n'], 575)
        self.assertAlmostEqual(result['signal']['mean'], -1/3)
        self.assertAlmostEqual(result['repeatable_fraction']['mean'], -.5)


if __name__ == '__main__':
    unittest.main()
