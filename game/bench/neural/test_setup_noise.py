"""E1427. Signed predecessor residuals and registration-level inference."""
import unittest

import numpy as np

import setup_noise as trial


class SetupNoise(unittest.TestCase):
    def test_conditional_alternative_represents_the_whole_complement(self):
        p = np.array([.3, .6, .1])
        scores = np.array([[.4, .7, -1.], [-.3, .1, 1.], [.5, -.4, 1.]])
        before = np.array([-.8, .25])
        expected = (p[:, None, None]*(scores[:, None, :]-before[None, :, None])**2).sum((0, 1))
        ordinary = np.zeros(3)
        for b in (0, 2):
            q = trial.mass(dict(scores=np.log(p), actions=[1, b]))
            self.assertAlmostEqual(q, .6)
            _, count, saved, single, mixed = trial.moments(q, scores[[1, b]], before).T
            ordinary += p[b]/.4*single
            mean = .6*scores[1]+.4*scores[b]
            np.testing.assert_allclose(mixed, ((mean-before[:, None])**2).sum(0))
            np.testing.assert_allclose(single-mixed, count*saved, atol=1e-14)
        np.testing.assert_allclose(ordinary, expected)

    def test_signed_terminal_and_unequal_horizons(self):
        endpoints = np.array([[.1, .8, 1.], [.1, -.2, -1.]])
        for b in ([-.8], [-1., 0., .1, .7]):
            result = trial.moments(.5, endpoints, np.array(b))
            np.testing.assert_allclose(result[:, 2], [0., .25, 1.])
        with self.assertRaises(ValueError):
            trial.moments(.5, endpoints, np.array([1.1]))

    def test_previous_turn_uses_only_actual_main_rows_and_first_eligible_opening(self):
        game = np.array([[1, 1, 0, .8], [2, 2, 0, -.3], [5, 2, 1, .6], [8, 2, 0, .7],
                         [9, 3, 2, -.1], [10, 3, 0, .2], [12, 3, 0, .5]])
        root = dict(tick=17, turn=3, value=.2)
        np.testing.assert_array_equal(trial.previous(game, 3, root), [-.3, .7])
        self.assertEqual(len(trial.previous(game, 4, None)), 0)
        for target, wrong in ((3, None), (4, root), (2, root), (3, dict(root, value=.5))):
            with self.assertRaises(ValueError):
                trial.previous(game, target, wrong)

    def test_control_preserves_terminal_mean_and_can_lose_on_held_rows(self):
        held = np.array([False, False, True])
        q = .7
        before = np.array([-.3, .4])
        scores = np.array([[.1, .7, -1.], [-.3, .6, 1.]])
        scale = np.sqrt(len(before)*q*(1-q))
        gaps = np.array([[[1., 0., 2.], [0., 1., -1.], scale*(scores[0]-scores[1])]])
        beta, saved = trial.control(gaps, held, (0, 1))
        np.testing.assert_allclose(beta, [2., -1.])
        # Independently enumerate the two live choices, including both baselines.
        p = np.array([q, 1-q])
        original = scores[:, 2:]-before
        forecasts = scores[:, :2]
        corrected = original-((forecasts-p@forecasts)@beta)[:, None]
        np.testing.assert_allclose(p@corrected, p@original)
        self.assertAlmostEqual(saved.item(), (p@(original**2-corrected**2)).sum())
        self.assertLess(saved.item(), 0)

    def test_bootstrap_keeps_learners_together_and_includes_no_fork_games(self):
        rows = np.zeros((4, 2, 3, 5))
        # In each registration two learners have a fork and two do not.
        # The correctly paired resamples have zero sampling dispersion.
        scores = np.array([[.25, .5, 1.], [-.25, -.5, -1.]])
        for i in range(4):
            rows[i, i % 2] = trial.moments(.5, scores, np.zeros(1 if i < 2 else 3))
        result = trial.summarize(rows, draws=100)
        self.assertEqual((result['scheduled'], result['forks'], result['previous_mains']), (8, 4, 8))
        self.assertEqual(result['terminal']['saved_per_game']['ci95'], [.5, .5])
        self.assertEqual(result['terminal']['saved_per_row']['estimate'], 1.)
        self.assertEqual(result['one']['saved_per_game']['estimate'], .5*.25**2)


if __name__ == '__main__':
    unittest.main()
