"""E1159 regression and resampling invariants."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import redraw_effects as study


class Effects(unittest.TestCase):
    def test_pair_slope_centers_each_resample(self):
        x = np.arange(144, dtype=float)
        y = 3-2*x
        draws = np.random.default_rng(31).multinomial(144, np.full(144, 1/144), 100)/144
        stats = study.statistics(x, y, (draws, draws[::-1]))
        self.assertAlmostEqual(stats['slope'], -2.)
        np.testing.assert_allclose(stats['slope95'], [-2., -2.])
        with self.assertRaisesRegex(ValueError, 'variation'):
            study.statistics(np.ones_like(x), y, (draws, draws))

    def test_sibling_duplicate_and_repeated_opponents_share_the_pair(self):
        grid = np.zeros((4, 2, 144, 2, 4), np.int32)
        grid[:, 0, ::2, 0, 0] = 1
        grid[:, 1, ::2, 0, 1:] = 1
        d = np.random.default_rng(47).multinomial(144, np.full(144, 1/144), 100)/144
        output = dict(study.combine(grid, grid, (d, d)))
        self.assertEqual(output['medium']['pooled95'], output['transfer']['pooled95'])
        self.assertEqual(output['hard_minus_transfer']['pooled_pp'], -100)
        self.assertEqual(output['transfer']['wins'], [[0, 864]]*2)
        grid[0, 0, 10, 1, 0] = 1
        with self.assertRaisesRegex(ValueError, 'controls'):
            dict(study.combine(grid, grid, (d, d)))


if __name__ == '__main__':
    unittest.main()
