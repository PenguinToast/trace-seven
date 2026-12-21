"""E956. A donor supplies only a registered-list response, never the score label."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from registration_transfer import align, compare


class Transfer(unittest.TestCase):
    def test_crossed_inputs_are_reindexed_by_frozen_model(self):
        x = np.zeros((4, 6, 2, 6))
        y = x.copy()
        y[:, :, :, 2] = np.arange(4)[:, None, None]
        self.assertEqual(align((x, y))[:, 0, 0, 2].tolist(), [1, 0, 3, 2])
        y[2, 0, 0, 1] = 1
        with self.assertRaisesRegex(ValueError, 'Different openings'):
            align((x, y))

    def test_constant_shift_transfers_without_donor_outcomes(self):
        x = np.tile([1., 1., .75, .5, .8, .6], (4, 5, 2, 1))
        other = np.tile([1., 0., .5, .25, .8, .6], (4, 5, 2, 1))
        stats = compare(x, other)
        self.assertEqual(stats['value_dependence'], 0.)
        self.assertEqual(stats['real_over_donor']['mean'], 0.)
        # Odds ratios of three on both deals.
        other[..., 2:4] = [.9, .75]
        self.assertAlmostEqual(compare(x, other, odds=True)['shift_pp'], 0.)
        other[..., 1] = 1
        self.assertAlmostEqual(compare(x, other, odds=True)['real_over_donor']['mean'], 0.)

    def test_attenuating_noise_can_improve_over_both_individual_forecasts(self):
        x = np.tile([1., 1., .75, .5, .8, .6], (4, 5, 2, 1))
        x[:, :, 1, 2] = .25
        other = x[:, :, ::-1].copy()
        stats = compare(x, other)
        self.assertEqual(stats['real_over_donor']['mean'], 0.)
        self.assertEqual(stats['real_over_average']['mean'], -.0625)
        self.assertEqual(stats['value_dependence'], 2.)
        self.assertEqual(stats['keep_dependence'], 0.)


if __name__ == '__main__':
    unittest.main()
