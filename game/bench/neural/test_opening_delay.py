"""Checks for the E1279 delay and attenuation report."""
from math import log
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import opening_delay as delay


class OpeningDelay(unittest.TestCase):
    def test_exact_adjacent_openings_and_incoming_outgoing_identity(self):
        # Drop a pre-opening prompt, include two reactions on the next
        # Corp turn, and never join across a round without a Runner main.
        game = np.zeros((10, 6))
        game[:, 1] = [1, 1, 1, 1, 2, 2, 2, 3, 4, 5]
        game[:, 2] = [2, 0, 1, 0, 2, 2, 0, 2, 0, 0]
        game[:, 4] = np.arange(10)*-.125
        first, second = delay.links(game)
        self.assertEqual(first, (2, 1, 2, .75))
        self.assertEqual(second, (1, 0, 0, 1.125))
        np.testing.assert_array_equal(first[:3], np.bincount(game[2:7, 2].astype(int)))
        game[:, 2] = 1
        self.assertEqual(list(delay.links(game)), [])

    def test_matching_log_total_instead_of_average_weight(self):
        rate = delay.calibrate(7, 19)
        self.assertAlmostEqual(7*log(rate)+19*log(.95), 26*log(.8))
        self.assertAlmostEqual(delay.calibrate(7, 0), .8)
        with self.assertRaises(ValueError):
            delay.calibrate(0, 1)

    def test_fixed_main_cutoff_and_one_global_calibration(self):
        rows = np.asarray([(lane, index, *entry)
                           for index in range(430) for lane in range(4)
                           for entry in ((4, 3, 0, 1.), (4, 1, 3, .5), (1, 0, 4, .25))])
        result = delay.report(rows, draws=10)
        self.assertAlmostEqual(result['main_decay'], delay.calibrate(9, 11))
        four = result['four']
        self.assertEqual(four['links'], 3440)
        self.assertEqual(four['short'], 1720)
        self.assertAlmostEqual(four['short_source_share']['estimate'], 2/3)
        for mode, m, p in [('ordinary', .8, .8), ('calibrated', result['main_decay'], .95)]:
            scores = four[mode]
            self.assertAlmostEqual(scores['median'], m**4 * (p**3+p**4)/2)
            self.assertAlmostEqual(scores['mean']['estimate'], scores['median'])
            self.assertAlmostEqual(scores['short_weight_share']['estimate'], 1/(1+p))
            self.assertAlmostEqual(scores['short_suffix_share']['estimate'], 1/(1+.5*p))
            np.testing.assert_allclose(scores['concentration_gain']['ci95'], 1/(1+.5*p)-2/3)
        # No source magnitudes may affect the choice of rates.
        rows[:, 5] = 1.
        other = delay.report(rows, draws=10)
        self.assertEqual(result['main_decay'], other['main_decay'])
        self.assertNotEqual(four['short_source_share'], other['four']['short_source_share'])


if __name__ == '__main__':
    unittest.main()
