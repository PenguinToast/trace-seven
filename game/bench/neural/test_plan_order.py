"""E1266. Order sensitivity, control permutation and paired measurement."""
from pathlib import Path
from random import Random
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_order as order


def events(*windows):
    return np.array([(*key, j, 10+j, kind)
                     for key, kinds in windows for j, kind in enumerate(kinds)], np.int32)


class Order(unittest.TestCase):
    def test_zero_short_windows_and_reversal_with_repeated_kind(self):
        seq = [2, 1, 2, 4]
        table = events(((0, 0, 0), seq), ((0, 1, 0), seq[::-1]),
                       ((2, 0, 1), [3]), ((2, 1, 1), [4]*8))
        out = order.encode(table, 0, 0)
        self.assertEqual(out.shape, (430, 2, 2, 2, 128))
        np.testing.assert_allclose(out[0, 0, 0, 0, :5], np.array([0, 1, 2, 0, -3])/np.sqrt(20))
        np.testing.assert_array_equal(out[0, 0, 0, 0], -out[0, 1, 0, 0])
        self.assertFalse(out[1:].any())
        self.assertFalse(out[:, :, 1].any())
        np.testing.assert_allclose(out.sum(-1), 0., atol=1e-15)

    def test_shuffling_is_local_to_one_sequence_and_independent_of_ticks(self):
        seq = list(range(1, 11))
        table = events(((0, 0, 0), seq), ((3, 1, 1), seq))
        only = table[10:].copy()
        only[:, 4] += 250
        for slot, draw in ((0, 0), (0, 1), (1, 1)):
            out = order.encode(table, slot, draw)
            observed, shuffled = out[3, 1, 1]
            perm = seq.copy()
            Random(f'plan-order/{slot}/{draw}/3/1/1').shuffle(perm)
            np.testing.assert_array_equal(shuffled[perm], observed[seq])
            np.testing.assert_array_equal(out[3], order.encode(only, slot, draw)[3])
            self.assertFalse(np.array_equal(shuffled, observed))

    def test_reject_missing_ordinal_and_reordered_groups(self):
        table = events(((0, 0, 0), [1, 2, 3]), ((1, 0, 0), [3, 1]))
        with self.assertRaisesRegex(ValueError, 'sequence'):
            order.encode(table[1:], 0, 0)
        with self.assertRaisesRegex(ValueError, 'group'):
            order.encode(np.roll(table, 2, axis=0), 0, 0)

    def test_forecasts_match_separate_original_fits_on_draw_zero_only(self):
        rng = np.random.default_rng(1266)
        x = rng.normal(size=(144, 12))
        types = order.original.contrast(rng.integers(0, 8, (144, 2)), 8)
        targets = rng.normal(size=(3, 144, 2, 2, 8))
        train = np.arange(144) % 3 != 0
        held = ~train
        targets[1:] = np.nan
        targets[0, held] = np.nan
        baseline, extended = order.forecasts(x, types, targets, train, held)
        for v in (0, 1):
            ref, full, _ = order.original.predict(x[train], types[train], targets[0, train, :, v],
                                                  np.zeros(train.sum()), x[held], types[held])
            np.testing.assert_allclose(baseline[:, :, v], ref, atol=1e-12)
            np.testing.assert_allclose(extended[:, :, v], full, atol=1e-12)

    def test_paired_signal_uses_all_draws_but_error_uses_new_draws(self):
        ids = np.tile(np.arange(0, 430, 3), 4)
        pair = order.original.Paired(ids, np.repeat(np.arange(4), 144))
        keep = np.ones(576, bool)
        targets = np.ones((3, 576, 2, 1))
        targets[0, :, 0] = -1
        targets[:, :, 1] = 2
        ref = np.zeros((576, 2, 1))
        report = order.compare(pair, keep, targets, ref, np.ones_like(ref))
        self.assertAlmostEqual(report['observed']['signal']['mean'], -1/3)
        self.assertAlmostEqual(report['shuffled']['signal']['mean'], 4)
        self.assertAlmostEqual(report['paired']['signal']['mean'], -13/3)
        self.assertEqual(report['observed']['new']['gain']['mean'], 1)
        self.assertEqual(report['paired']['gain']['interval95'], [-2, -2])


if __name__ == '__main__':
    unittest.main()
