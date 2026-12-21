"""E918. Verify delayed credit and the matched projection risk on CPU."""
from itertools import product
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_transfer
import tail_switch as t
from test_actor_transfer import observation


class TailSwitch(unittest.TestCase):
    def test_each_lag_and_final_nine_unchanged(self):
        for lag in range(65):
            base, slow = t.traces(np.zeros(lag+1), 1)
            self.assertEqual(base[0], float(np.float32(.8**lag)))
            expected = .8**min(lag, 8) * .95**max(0, lag-8)
            self.assertEqual(slow[0], float(np.float32(expected)))
            np.testing.assert_array_equal(slow[-9:], base[-9:])

        values = np.random.default_rng(918).uniform(-1, 1, 69)
        base, slow = t.traces(values, -1)
        # Verify the return by an independent dot product of TD errors.
        k = np.arange(len(values))
        coef = .8**np.minimum(k, 8) * .95**np.maximum(k-8, 0)
        td = np.diff(np.r_[values, -1])
        expected = [coef[:len(values)-i] @ td[i:] for i in k]
        np.testing.assert_array_equal(slow, np.array(expected, dtype=np.float32))
        np.testing.assert_array_equal(slow[-9:], base[-9:])

    def test_frozen_clipping_ignores_forced_opposing_and_fitted_moves(self):
        pos = observation([.5, .5], [.7, .3], 0)
        neg = observation([.5, .5], [.7, .3], 1)
        other = pos.copy()
        other[1] = 1
        forced = observation([1.], [1.], 0, value=-.9)
        rows = np.array([pos, neg, forced, other]*19)
        bands = t.game(rows, 0)
        np.testing.assert_array_equal(bands[:, t.N], [9, 23, 6])
        sums = bands.sum(0)
        self.assertEqual(sums[t.OUTSIDE], 38)
        self.assertEqual(sums[t.SAT], 19)
        self.assertEqual(sums[t.SLOW_SAT], 19)
        self.assertEqual(bands[0, t.RAW_CHANGE], 0.)
        self.assertGreater(bands[2, t.RAW_CHANGE], bands[2, t.CLIP_CHANGE])
        expected = actor_transfer.game(rows, 0)[-1]
        for here, there in ((t.RAW, actor_transfer.RAW), (t.CLIP, actor_transfer.CLIPPED)):
            self.assertAlmostEqual(sums[here], expected[there])
        rows[:, 7] = 12.
        np.testing.assert_array_equal(bands, t.game(rows, 0))
        rows[0, 13] += .01
        with self.assertRaisesRegex(ValueError, 'KL'):
            t.game(rows, 0)

    def test_copying_noisy_terminal_is_charged_its_full_mean_variance(self):
        # True target mean zero. Scoring against the same sampled result
        # would let a pure copy win with apparent error zero.
        n = 4
        games = np.zeros((2**n, n, t.CLIP_CHANGE+1))
        games[:, :, t.N] = 1000.
        games[:, :, t.TARGET] = list(product((-1., 1.), repeat=n))
        games[:, :, t.SLOW_CLIP] = games[:, :, t.TARGET]
        weights = np.array([[1]*n, [2, 1, 1, 0], [0, 1, 1, 2]])
        out = t.risk(games, weights, t.CLIP, t.SLOW_CLIP)
        self.assertAlmostEqual(out['base']['risk'], 0.)
        self.assertAlmostEqual(out['switch']['risk'], 1/n)
        self.assertAlmostEqual(out['delta'], 1/n)


if __name__ == '__main__':
    unittest.main()
