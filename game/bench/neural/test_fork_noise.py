"""Paired variance and whole-registration inference on matched action forks."""
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fork_noise import compare


class ForkNoise(unittest.TestCase):
    def setUp(self):
        self.index = np.tile(np.arange(430), 4)

    def test_average_each_independent_cross_law_product(self):
        old = np.broadcast_to(np.array([[1, 0], [0, 1], [1, 0]], np.uint8)[:, None], (3, 1720, 2))
        new = np.broadcast_to(np.array([[0, 1], [0, 0]], bool)[:, None], (2, 1720, 2))
        out = compare(self.index, old, new)
        self.assertEqual(out['draws'], dict(old=3, new=2))
        self.assertEqual([r['gap'] for r in out['by_draw']['old']], [1, -1, 1])
        for name, expected in dict(ms=-.5, a=-2/3, b=1/6, gap=-5/6, relative_reduction=.5,
                                   repeatable=-1/6, old_noise=7/6, new_noise=2/3, noise_ratio=4/7).items():
            effect = out['effects'][name]
            self.assertAlmostEqual(effect['estimate'], expected)
            np.testing.assert_allclose(effect['paired95'], [expected, expected])
        json.dumps(out, allow_nan=False)

    def test_draws_and_slots_follow_registration_not_row(self):
        # Every registration has two unchanged games, including absent
        # decisions, and opposite changes in the other two learners.
        index = self.index.reshape(4, 430).copy()
        index[1::2] = index[1::2, ::-1]
        old = np.zeros((3, 1720, 2))
        new = np.zeros((1, 1720, 2))
        new[0, :, 0] = np.tile(np.arange(430) < 215, 4)
        new[0, 860:] = new[0, 860:, ::-1]
        out = compare(index.ravel(), old, new)
        self.assertEqual(out['effects']['ms']['paired95'], [.5, .5])
        self.assertEqual(out['effects']['gap']['paired95'], [0., 0.])
        self.assertEqual([s['delta_gap'] for s in out['by_slot']], [.5, .5, -.5, -.5])
        for key in ('relative_reduction', 'noise_ratio'):
            self.assertIsNone(out['effects'][key]['estimate'])
            self.assertIsNone(out['effects'][key]['paired95'])

    def test_keep_signed_noise_for_continuous_scores(self):
        old = np.broadcast_to([1., 0.], (3, 1720, 2))
        new = np.broadcast_to([.75, .5], (1, 1720, 2))
        out = compare(self.index, old, new)
        self.assertEqual(out['new']['noise'], -3/16)
        self.assertEqual(out['effects']['noise_ratio']['estimate'], -.25)
        self.assertEqual(out['effects']['relative_reduction']['estimate'], 15/16)

    def test_reject_partial_or_misassigned_observations(self):
        old = np.zeros((3, 1720, 2))
        index = self.index.copy()
        index[0], index[431] = index[431], index[0]
        with self.assertRaisesRegex(ValueError, 'registrations'):
            compare(index, old, old)
        with self.assertRaisesRegex(ValueError, 'three'):
            compare(self.index, old[:2], old)
        for invalid in (old[:0], old[:, :-1], old[:, :, :1], old+np.nan, old+1.1):
            with self.assertRaises(ValueError):
                compare(self.index, old, invalid)


if __name__ == '__main__':
    unittest.main()
