"""Actor weights depend on a complete binary menu and fixed calibration."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import menu_scale as scale


class MenuScaleTest(unittest.TestCase):
    def test_no_choice_dependence_or_credit_clock_change(self):
        rows = np.zeros((4, 14))
        rows[:, 2] = [2, 1, 3, 2]
        rows[:, 4] = 1
        rows[:, 5] = [.2, -.9, .3, .5]
        rows[:, 6] = [.01, 1, .01, .99]
        rows[:, 8] = [3, -1, 4, 2]
        item = scale.game(rows, 0)
        a = scale.advantage(np.array([.2, .3, .5]), 1).astype(np.float32)
        self.assertEqual((item[scale.N], item[scale.BINARY], item[scale.RARE]), (3, 2, 1))
        self.assertAlmostEqual(item[scale.FIXED], 4*a[1])
        self.assertAlmostEqual(item[scale.CHANGE], scale.weight(.01)*item[scale.BASE])
        self.assertAlmostEqual(item[scale.BASE], 3*float(a[0])+2*float(a[2]))
        self.assertAlmostEqual(item[scale.TAIL], 2*(.99*float(a[0]))**2)
        self.assertEqual(item[scale.TARGET], .8*3+.7*4+.5*2)

    def test_never_fit_amplitude_on_test_games(self):
        n = scale.GAMES
        train = np.ones((4, n, 13))
        train[:, :, scale.SCALED] = 4.
        test = train.copy()
        test[:, :, scale.SCALED] = 1.
        out = scale.evaluate(train, test, np.ones((3, n), int))
        self.assertEqual((out['factor'], out['rms_ratio']), (.5, .5))


if __name__ == '__main__':
    unittest.main()
