"""The sampled action term must be matched by the whole legal menu."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from action_control import calibrate, control, evaluate, fit, games, summarize
from step_fit import WIDTH, centered


class ActionControlTest(unittest.TestCase):
    def test_expected_gradient_survives_uneven_menus_and_nonuniform_draws(self):
        count = np.array([2, 3])
        p = np.array([.8, .2, .1, .3, .6])
        slope = np.array([.3, -.7])
        x, p = centered(np.array([[1., 2], [4, 1], [0, -2], [1, 1], [2, -3]]), np.log(p), count)
        z = np.array([.5, -.8, .4, .7, -.9])
        result = np.zeros(2)
        stock = result.copy()
        biased = result.copy()
        for i in range(2):
            for j in range(3):
                rows = np.array([i, 2+j])
                mass = p[i]*p[2+j]
                delta = control(x[rows], x, p) @ slope
                sampled = x[rows].T @ z[rows]
                q = x[rows] @ slope
                stock += mass*sampled
                result += mass*(sampled-1.7*delta)
                biased += mass*(sampled-1.7*x[rows].T @ q)
        np.testing.assert_allclose(result, stock, atol=1e-14)
        self.assertGreater(np.linalg.norm(biased-stock), .5)

    def test_interleaved_seat_menus_use_their_own_decision_clocks(self):
        rows = np.array([[0, 0, 2, 1, +1], [0, 1, 3, 2, -1], [1, 0, 2, 0, -1],
                         [0, 0, 2, 0, +1], [1, 1, 4, 1, +1]])
        features = np.arange(13.)[:, None]**2
        tape = (features, np.zeros(13), rows, np.array([.1, 0, -.2, .5, 0]), np.arange(2), 'test')
        (i, gae, choice, x, p), (j, gae2, choice2, _, _) = games(tape, 0)
        self.assertEqual((i, j), (0, 1))
        np.testing.assert_allclose(gae, [.8, .5])
        np.testing.assert_allclose(gae2, [-.8])
        np.testing.assert_allclose(choice[:, 0], [.5, -7.5])
        np.testing.assert_allclose(choice2[:, 0], [-5.5])
        np.testing.assert_allclose(p, .5)
        np.testing.assert_allclose(x[:, 0], [-.5, .5, -7.5, 7.5])

    def test_duplicate_registrations_stay_out_of_both_fit_and_calibration(self):
        rng = np.random.default_rng(628)
        grams = np.tile(np.eye(3), (5, 1, 1))
        products = rng.normal(size=(5, 3))
        original = fit(grams, products)
        products[[4, 0]] *= -10
        grams[[4, 0]] *= 2
        np.testing.assert_array_equal(original[4], fit(grams, products)[4])
        ids = np.array([0, 1, 2, 3, 4, 4])
        folds = np.tile(ids, 2)
        observed, test, cal = rng.normal(size=(3, 12, 3))
        _, alpha = calibrate(folds, observed, test, cal)
        observed[folds == 4] *= 100
        corrected, changed = calibrate(folds, observed, test, cal)
        self.assertEqual(alpha[4], changed[4])
        self.assertNotEqual(alpha[3], changed[3])
        np.testing.assert_allclose(corrected[folds == 4], (observed-test*alpha[4])[folds == 4])
        summary = summarize(ids, observed, .5*observed)
        self.assertEqual(summary['groups'], 5)
        self.assertEqual(summary['games'], 12)
        np.testing.assert_allclose(summary['paired95'], [.25, .25])
        self.assertEqual(*summary['mean_cosine'])

    def test_exact_binary_advantages_remove_sampling_noise_in_both_fits(self):
        # Every fold sees three left draws for each right draw. Set the value
        # so that the one-step GAE equals the selected action's score.
        ids = np.arange(20)
        pick = ids // 15
        z = 2*pick-1
        rows = np.column_stack((ids, ids*0, ids*0+2, pick, z))
        features = np.zeros((40, WIDTH))
        features[1::2, 0] = 1.
        tape = (features, np.tile(np.log([.75, .25]), 20), rows, z-(pick-.25), ids, 'test')
        result = evaluate([tape, tape], 0)
        # Stock scalar gradient is x². The correction leaves exactly E[x²].
        expected = (.75*.25**2+.25*.75**2)**2/(.75*.25**4+.25*.75**4)
        for method in ('action', 'game'):
            self.assertAlmostEqual(result[method]['ratio'], expected)


if __name__ == '__main__':
    unittest.main()
