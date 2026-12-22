"""Check the search projection against exact independent continuations."""
from itertools import product
import unittest

import numpy as np

import fork_depth as depth


class Depth(unittest.TestCase):
    def test_exact_bias_and_variance_with_correlated_forecast_and_win(self):
        # Forecast and terminal gap use the same fair coin within each
        # future. Earlier three forecasts are noisier but have the same mean.
        coin = np.array(list(product([0., 1.], repeat=5))).T
        samples = .25 + (coin-.5)*np.array([1., 1., 1., .5, .5])[:, None]
        report = depth.moments(samples, coin)
        self.assertAlmostEqual(report['bias2'].mean(), .25**2)
        self.assertAlmostEqual(report['variance'].mean(), .25**2)
        self.assertAlmostEqual(report['gain4'].mean(), .5**2 - .25**2 - .25**2/4)
        self.assertFalse(depth.moments(coin, coin)['bias2'].any())

    def test_do_not_score_the_suffix_that_led_to_the_switch(self):
        coin = np.array(list(product([-1., 1.], repeat=5))).T
        for k, expected in ((1, .5), (2, .25), (4, 5/16)):
            p, change = depth.choose(coin, coin, k)
            self.assertAlmostEqual(p.mean(), expected)
            self.assertAlmostEqual(change.mean(), 0.)

    def test_sign_and_all_untriggered_games(self):
        gap = np.tile([-1., 1., 0.], (5, 1))
        p, change = depth.choose(gap, gap, 4)
        np.testing.assert_equal(p, [1., 0., 0.])
        np.testing.assert_equal(change, [100., 0., 0.])


if __name__ == '__main__':
    unittest.main()
