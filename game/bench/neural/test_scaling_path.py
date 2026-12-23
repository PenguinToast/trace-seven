"""Learning curve regression checks for fresh deals at identical weights."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scaling_path import GAMES, measure


class ScalingPath(unittest.TestCase):
    def test_matched_slope_and_duplicate_endpoints(self):
        draws = (np.full((2, 144), 1/144),)*2
        for n in (35, 36):
            x = np.array([2*k+j for k in range(12) for j in range(3)])[:n]
            y = np.broadcast_to(x[:, None, None], (n, 4, 144))
            d = measure(x, y, draws)
            self.assertEqual(d['fit']['paired'][0], x[-1])
            self.assertAlmostEqual(d['per_100k']['paired'][0], 200000/GAMES, places=4)
            self.assertEqual(d['recent']['paired'][0], x[-1]-12)
            self.assertEqual(d['since_start']['paired'][0], n-34)
            drift = np.arange(n)[:, None, None]//3
            r = measure(x, y+drift, draws)
            self.assertEqual(r['redraw_sum']['paired'][0], 11)
            self.assertEqual(r['matched_sum']['paired'][0], x[-1])
            self.assertEqual(r['median_absolute_redraw'], 1)
            self.assertEqual(r['median_absolute_full_course'], 2)
            x[3] += 1
            with self.assertRaises(ValueError):
                measure(x, y, draws)


if __name__ == '__main__':
    unittest.main()
