import sys
from pathlib import Path
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

from opening_shift import check_scores
from opening_shift_score import contrast, summary


class OpeningShiftTest(unittest.TestCase):
    def test_proposal_averages_to_full_menu_effect(self):
        # Tied original favorite, new best outside the top two. The runner-up
        # gets mass from both components. Include shifts of either sign.
        p = np.array([[.4, .4, .1, .1], [.1, .2, .6, .1], [.15, .7, .1, .05]])
        rewards = np.array([.9, .7, .1, .6])
        expected = (p[1:]-p[0]) @ rewards
        observed = []
        for b in range(1, 4):
            stats = contrast(np.log(p), [0, b], 1.)
            self.assertAlmostEqual(stats['inverse'][0], 1.5 if b == 1 else 6.)
            self.assertEqual(stats['outside'][0], b != 2)
            observed.append(stats['weight']*(rewards[b]-rewards[0]))
        np.testing.assert_allclose(np.array([2/3, 1/6, 1/6]) @ observed, expected)

    def test_binary_and_no_change(self):
        z = np.array([[1., -1.], [1., -1.], [-1., 1.]])
        stats = contrast(z, [0, 1], .6)
        np.testing.assert_array_equal(stats['inverse'], [1, 1])
        np.testing.assert_allclose(stats['weight'], stats['movement'])
        self.assertEqual(stats['weight'][0], 0.)
        np.testing.assert_array_equal(stats['rest'], [0, 0])

    def test_parent_and_choice_guards(self):
        scores = [[1., 2.]]*4
        with self.assertRaises(ValueError):
            check_scores(scores, dict(scores=[1., 2.00000001]))
        with self.assertRaises(ValueError):
            contrast(np.array(scores), [0, 1], 1.)
        with self.assertRaises(ValueError):
            contrast(np.array(scores), [1, 1], 1.)

    def test_no_root_kept_and_learner_contrasts_cancel_within_registration(self):
        z = np.log(np.array([[.8, .2]]+[[.2, .8]]*3))
        positive = (z, [0, 1], 1.)
        negative = (z, [0, 1], -1.)
        samples = [positive, None]*215 + [negative, None]*215 + [None]*860
        result = summary(samples, 1.)
        self.assertEqual(result['eligible'], 430)
        for r in result['estimates'].values():
            np.testing.assert_allclose(r['by_slot'], [30., -30., 0., 0.])
            self.assertEqual(r['effect'], [0., 0., 0.])
            self.assertAlmostEqual(r['movement'], .15)


if __name__ == '__main__':
    unittest.main()
