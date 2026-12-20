"""Only strictly future policy randomness can be subtracted without a correction."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from future_credit import accumulate, coefficient, fold_step, future


class FutureCredit(unittest.TestCase):
    def test_later_moves_of_each_seat_keep_their_sign_and_stay_in_their_game(self):
        result = future(np.array([0, 1, 1, 0, 0, 1]), np.array([0, 0, 1, 1, 0, 1]),
                        np.arange(1., 7.)[:, None])
        np.testing.assert_array_equal(result[:, 0], [1, -9, 6, -5, 0, 0])

    def test_exact_two_decision_tree_keeps_expected_gradient(self):
        # The first move determines the second menu probabilities. Either
        # move can affect the final result. Center the response within menu.
        actual = np.zeros(3)
        for first in (0, 1):
            p = .8 if first else .25
            for second in (0, 1):
                chance = (.6 if first else .4)*(p if second else 1-p)
                z = float(first == second)
                x = np.array([first-.6, second-p])[:, None]
                game = np.zeros(2, dtype=int)
                later = future(game, np.array([0, 0]), x)
                credit = np.column_stack((np.full(2, z), z-later[:, 0], z-later[:, 0]-x[:, 0]))
                actual += chance * accumulate(game, x, credit, 1)[0, :, 0]
        self.assertAlmostEqual(actual[0], actual[1])
        self.assertGreater(abs(actual[2]-actual[0]), .1)

    def test_only_fit_games_determine_scores_and_only_calibration_controls_scale(self):
        rng = np.random.default_rng(612)
        game = np.repeat(np.arange(4), 4)
        seat = np.tile([0, 1], 8)
        scores = rng.normal(size=(16, 3))
        labels = rng.normal(size=(16, 2))
        train = np.array([True, False, True, False])
        original = fold_step(scores, labels, game, seat, train)
        labels[~train[game]] *= 10
        np.testing.assert_array_equal(original, fold_step(scores, labels, game, seat, train))
        y = np.array([[2., 3.], [0., 1.]])
        c = np.stack([y*2, -y, np.zeros_like(y)], axis=1)
        np.testing.assert_allclose(coefficient(y, c), [.5, -1, 0])


if __name__ == '__main__':
    unittest.main()
