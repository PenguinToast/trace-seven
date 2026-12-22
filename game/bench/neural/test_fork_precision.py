"""Precision depends on openings, shared draws and the fixed course geometry."""
import unittest

import numpy as np

import fork_precision as study


class PrecisionTest(unittest.TestCase):
    def test_duplicating_an_opponent_cannot_multiply_information(self):
        rng = np.random.default_rng(13)
        delta = rng.integers(-1, 2, (4, 144, 1))
        families = np.eye(144)
        self.assertEqual(study.sensitivity(delta, families),
                         study.sensitivity(np.repeat(delta, 3, axis=2), families))

    def test_check_direction_and_scale_on_shared_siblings(self):
        x = np.tile(np.array([1, -1]), 72)
        games = np.tile(x[None, :, None], (4, 1, 1))
        stat = study.sensitivity(games, np.eye(144))
        self.assertAlmostEqual(stat['se'], 100/np.sqrt(286))
        self.assertAlmostEqual(study.NORMAL.cdf(stat['detect80']/stat['se']-study.Z), .8)
        self.assertLess(stat['at'][1], stat['at'][3])
        self.assertLess(stat['at'][3], stat['at'][5])
        games[1::2] *= -1
        with self.assertRaisesRegex(ValueError, 'sampling unit'):
            study.sensitivity(games, np.eye(144))

    def test_constant_fast_lane_advantage_cancels_over_unchanged_handoffs(self):
        rows = np.zeros((10, 4, 3, 144, 1), dtype=bool)
        # Move a win between lists on both grids, keeping the contrast fixed.
        rows[1:, [1, 2], 0, 0] = 1
        rows[:-1, [1, 2], 2, 1] = 1
        v = study.redraw(rows)
        self.assertEqual(v['changes'], [0.]*9)
        self.assertEqual(v['outside'], 0)
        rows[1, 2, 0, 0] = 0
        self.assertAlmostEqual(study.redraw(rows)['changes'][0], -100/288)
        with self.assertRaises(ValueError):
            study.redraw(rows[:-1])


if __name__ == '__main__':
    unittest.main()
