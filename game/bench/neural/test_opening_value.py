from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from opening_value import Values, landmarks, summarize, tilt


class OpeningValues(unittest.TestCase):
    def test_skipped_turns_multiple_clicks_and_terminal_fallback(self):
        game = np.array([0, 0, 0, 0, 1, 1])
        turn = np.array([1, 1, 2, 4, 1, 1])
        residual = np.array([.8, .7, .5, .4, -1., -.3])
        np.testing.assert_allclose(landmarks(game, turn, residual, 1), [.3, .2, .1, .4, -1., -.3])
        np.testing.assert_allclose(landmarks(game, turn, residual, 2), [.4, .3, .1, .4, -1., -.3])
        # Under an earlier cutoff the game outcome must cancel exactly.
        residual[:4] -= 2
        np.testing.assert_allclose(landmarks(game, turn, residual, 2), [.4, .3, .1, -1.6, -1., -.3])
        with self.assertRaises(ValueError):
            landmarks(game, turn[::-1], residual, 2)

    def test_zero_mass_cannot_affect_action_gaps(self):
        p = torch.tensor([[.2, .8, 0.], [.1, .3, .6]])
        z = torch.randn(2, 3, 4)
        with torch.no_grad():
            head = Values(4)
            q = head(z, p)
            z[0, 2] = 10_000
            self.assertTrue(torch.allclose(q[p > 0], head(z, p)[p > 0]))
            self.assertTrue(torch.allclose((q*p).sum(1), torch.zeros(2), atol=1e-6))
            proposal = (1+tilt(q, p))*p
            self.assertTrue(torch.equal(proposal > 0, p > 0))
            self.assertTrue(torch.allclose(proposal.sum(1), torch.ones(2)))

    def test_each_registration_keeps_every_decision_in_a_draw(self):
        mean, low, high = summarize(np.array([0, 0, 1]), np.array([1., 3., 8.]),
                                    np.array([[2, 0], [0, 2]]))
        self.assertAlmostEqual(mean, 4.)
        self.assertAlmostEqual(low, 2.15)
        self.assertAlmostEqual(high, 7.85)


if __name__ == '__main__':
    unittest.main()
