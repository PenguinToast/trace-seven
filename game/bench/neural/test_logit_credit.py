"""E962. Verify centering, voluntary clocks and trajectory variance."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import logit_credit as logit


class CreditTest(unittest.TestCase):
    def test_expectation_preserved_for_either_binary_action(self):
        p = np.array([.03, .97])
        direction = np.array([-.6, .45])
        direction -= direction @ p
        raw = np.log(p)
        score, mass, covariance = logit.binary(p, direction)
        np.testing.assert_allclose(score, raw-p @ raw)
        np.testing.assert_allclose(mass, p @ (score**2))
        np.testing.assert_allclose(covariance, p @ (score*direction))
        a = np.array([-.2, .3])
        for c in (-.04, 0, .25):
            changed = (a-c*score)*direction+c*covariance
            self.assertAlmostEqual(p @ changed, p @ (a*direction))
        with self.assertRaisesRegex(ValueError, 'probability'):
            logit.binary(np.array([.5, 0.]), direction)

    def test_filter_after_same_seat_credit_and_correct_only_binary_menu(self):
        rows = np.zeros((5, 14))
        rows[:, 1] = [0, 1, 0, 0, 0]
        rows[:, 2] = [2, 2, 1, 4, 2]
        rows[:, 4] = [1, -1, 1, 1, 1]
        rows[:, 5] = [.1, -.3, -.7, .3, .5]
        rows[:, 6] = [.8, .5, 1, .35, .5]
        rows[:, 8] = [.3, 10, 10, -.8, .6]
        r = logit.measure(rows, 0)
        self.assertEqual((r[logit.ROWS], r[logit.USED]), (3, 2))
        score = .2*np.log(4.)
        self.assertAlmostEqual(r[logit.TD1], score*.2)
        self.assertAlmostEqual(r[logit.TD8], score*.9)
        self.assertAlmostEqual(r[logit.END], score*.9)
        self.assertAlmostEqual(r[logit.ACTOR], score*(.2+.8*(.2+.8*.5)))
        self.assertAlmostEqual(r[logit.GRAD], .3*(.2+.8*.6)-.8*.6+.6*.5)
        self.assertAlmostEqual(r[logit.NOISE], .3*(.2-.8)*np.log(4.))

    def test_lane_temperature_offset_is_removed_only_in_sensitivity(self):
        lanes = np.zeros((2, 3, logit.FIRST_MASS+1))
        lanes[:, :, [logit.USED, logit.ROWS, logit.ENERGY]] = 1.
        for lane, shift, gap in zip(lanes, [.04, -.01], [.5, -.2], strict=True):
            lane[:, logit.MASS] = [.1, .2, .4]
            lane[:, logit.CENTER] = lane[:, logit.MASS]*shift
            lane[:, logit.WEIGHTED_GAP] = lane[:, logit.MASS]*gap
            lane[:, logit.END] = lane[:, logit.CENTER]*gap
        out = logit.summarize(lanes, np.array([[1, 1, 1], [2, 0, 1]]))
        self.assertAlmostEqual(out['terminal_less_actor'][0], .011)
        np.testing.assert_allclose(out['gap_sensitivity']['centered'], 0., atol=1e-12)
        np.testing.assert_allclose(out['gap_sensitivity']['leave_one_lane_out'], [.002, .02])

    def test_variance_is_of_game_sums_and_row_scale_is_separate(self):
        g = np.array([[1., -1.], [3., -1.], [-2., -.5], [.1, .1]])
        d = np.array([[2., -1.], [1., 1.], [0., 1.], [.2, .8]])
        rows = np.zeros((len(g), logit.DD+1))
        for field, values in [(logit.GRAD, g), (logit.NOISE, d), (logit.GG, g*g),
                              (logit.GD, g*d), (logit.DD, d*d)]:
            rows[:, field] = values.sum(1)
        result = logit.projected(rows[None, ...], np.ones((2, len(g))), .3)
        new = g-.3*d
        ratio = np.var(new.sum(1))/np.var(g.sum(1))
        self.assertAlmostEqual(result['change_pct'][0], 100*(ratio-1))
        self.assertAlmostEqual(result['matched_pct'][0], 100*(ratio*(g*g).sum()/(new*new).sum()-1))


if __name__ == '__main__':
    unittest.main()
