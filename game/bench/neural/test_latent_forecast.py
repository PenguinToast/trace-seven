"""Future labels must not leak across games, seats or fitting folds."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import latent_forecast as probe


class LatentForecast(unittest.TestCase):
    def test_interleaved_seats_and_nonterminal_tails(self):
        data = dict(game=np.array([2, 4, 2, 2, 4, 2, 4, 2, 4]),
                    seat=np.array([0, 1, 1, 0, 0, 1, 1, 0, 1]),
                    phase=np.array([2, 3, 4, 2, 3, 2, 3, 4, 3]),
                    z=np.array([1, 1, -1, 1, -1, -1, 1, 1, 1]),
                    count=np.full(9, 3), v=np.arange(9)/10.)
        data.update({k: np.arange(9)[:, None] for k in ('context', 'mean', 'chosen', 'shuffled')})
        for seat, start, end, changed in [(0, 0, 7, True), (1, 1, 8, False)]:
            rows = probe.pairs(data, seat, 2)
            np.testing.assert_array_equal(rows['chosen'], [[start]])
            np.testing.assert_array_equal(rows['future'], [[end]])
            np.testing.assert_array_equal(rows['live'], [changed])
        with self.assertRaises(ValueError):
            probe.pairs(data, 0, 3)
        data['count'][0] = 1
        with self.assertRaises(ValueError):
            probe.pairs(data, 0, 2)

    def test_multivariate_forecast_uses_training_intercept(self):
        x, test = np.zeros((3, 2)), np.ones((4, 2))
        y = np.array([[1., 4.], [2., 5.], [3., 6.]])
        np.testing.assert_array_equal(probe.forecast(x, y, test, .1), [[2., 5.]]*4)

    def test_terminal_score_distinguishes_useful_from_irrelevant_dynamics(self):
        def sample(offset):
            z = np.tile([1., -1.], 4)
            echo = np.tile([1., 1., -1., -1.], 2)
            future = np.column_stack((z, echo))
            return dict(game=offset+np.arange(8), z=z, v=np.zeros(8), context=np.zeros((8, 2)),
                        mean=np.zeros((8, 2)), chosen=echo[:, None], shuffled=np.zeros((8, 1)),
                        future=future, future_value=z)

        def critic(x, seat):
            return x[:, seat]

        train, test = sample(0), sample(8)
        with self.assertRaisesRegex(ValueError, 'Repeated training games'):
            probe.losses(train, train, critic, 0)
        losses = probe.losses(train, test, critic, 0)
        self.assertTrue((losses['chosen_minus_menu_context'] < 0).all())
        np.testing.assert_array_equal(losses['chosen_minus_menu_brier'], np.zeros(8))
        for rows in (train, test):
            rows['chosen'] = rows['z'][:, None]
        losses = probe.losses(train, test, critic, 0)
        self.assertTrue((losses['chosen_minus_shuffled_brier'] < 0).all())
        # Changing only test labels must not change the prediction fed to the critic.
        altered = probe.losses(train, dict(test, future=-test['future']), critic, 0)
        np.testing.assert_array_equal(altered['chosen_brier'], losses['chosen_brier'])


if __name__ == '__main__':
    unittest.main()
