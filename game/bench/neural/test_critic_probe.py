"""Offline checks of the signed-value critic diagnostic. No recordings needed."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import critic_probe as probe


class CriticProbeTest(unittest.TestCase):
    def test_derivatives_match_losses_before_tanh_including_soft_targets(self):
        z = np.array([-3., -.55, 0., .9, 2.5])
        target = np.array([1., .4, .8, -.2, -1.])
        mse, bce = probe.derivatives(np.tanh(z), target)
        losses = (lambda x: (np.tanh(x)-target)**2,
                  lambda x: .81 * 2 * (np.logaddexp(0, 2*x) - 2*x*((1+target)/2)))
        eps = 1e-5
        for exact, loss in zip((mse, bce), losses):
            numeric = (loss(z+eps)-loss(z-eps))/(2*eps)
            np.testing.assert_allclose(exact, numeric, atol=1e-9, rtol=1e-8)
        # No arctanh required if the copied FP32 value has rounded to one.
        self.assertEqual(probe.derivatives(1., -1.), (0., 3.24))

    def test_forced_rows_receive_targets_but_do_not_tick_the_clock(self):
        rows = probe.trajectory([.1, -.9, .5, -.8], [3, 1, 2, 1], 1)
        np.testing.assert_array_equal(rows.target, np.float32([.975, .975, 1., 1.]))
        np.testing.assert_array_equal(rows.later, [1, 1, 0, 0])
        summary = probe.describe([rows], np.array([[0]]))
        self.assertEqual(summary['rows'], 4)
        self.assertEqual(summary['voluntary']['rows'], 2)
        self.assertEqual(summary['confident_wrong']['rows'], 2)
        # Brier uses the terminal result even when the .95 target differs.
        self.assertAlmostEqual(summary['brier'], (.9**2+1.9**2+.5**2+1.8**2)/16)
        self.assertAlmostEqual(summary['voluntary']['brier'], (.9**2+.5**2)/8)

    def test_matching_is_over_real_rows_but_draws_are_paired_by_game(self):
        short = probe.trajectory([0.], [2], 1)
        long = probe.trajectory([.5]*3, [2, 1, 1], -1)
        draws = np.array([[0, 0], [0, 1], [1, 1]])
        stats = probe.describe([short, long], draws)
        match = np.sqrt((4 + 3*2.25**2)/(4 + 3*3**2))
        self.assertAlmostEqual(stats['matching_scale'], match)
        self.assertAlmostEqual(stats['rms_ratio'], .81/match)
        self.assertAlmostEqual(stats['equal_game_rms_ratio'], .81*np.sqrt((4+9)/(4+2.25**2)))
        expected = np.percentile([.81, .81/match, .81/.75], [2.5, 97.5])
        np.testing.assert_allclose(stats['rms_ratio95'], expected)
        self.assertEqual(stats['by_later_choices']['80+']['rows'], 0)
        json.dumps(stats, allow_nan=False)

    def test_no_unverified_input_or_unusable_clock(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp)/probe.CALIBRATION
            path.parent.mkdir()
            path.write_bytes(b'not json')
            with self.assertRaisesRegex(ValueError, 'Changed forecasts'):
                probe.read_block(Path(tmp), probe.CALIBRATION)
        for values, menu, result in (([0.], [1], 1), ([np.nan], [2], 1), ([0.], [2], 0),
                                     ([0.], [2.5], 1), ([0., .5], [2], 1)):
            with self.subTest(values=values, menu=menu, result=result), self.assertRaises(ValueError):
                probe.trajectory(values, menu, result)


if __name__ == '__main__':
    unittest.main()
