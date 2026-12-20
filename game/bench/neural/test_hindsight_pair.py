"""Verify the paired estimator against an exactly enumerable policy."""
import sys
from pathlib import Path
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hindsight_pair import candidates, fit, log_odds, path


class Hindsight(unittest.TestCase):
    def test_exact_posterior_preserves_gradient_for_nonuniform_policy_and_repeated_draws(self):
        prior = np.array([.7, .2, .1])
        wins = np.array([.8, .1, .6])
        centered = np.eye(3)-prior
        expected = (prior*(2*wins-1)) @ centered
        scores = {}
        for z, likelihood in ((1, wins), (-1, 1-wins)):
            for i in range(3):
                for j in range(3):
                    p = prior[i]*likelihood[i]*prior[j]
                    odds = np.log(likelihood[i]/likelihood[j])
                    update = candidates(centered[i:i+1], centered[j:j+1], np.array([odds]))
                    for k, val in update.items():
                        scores[k] = scores.get(k, 0.)+p*z*val[0]
        for k in ('ordinary', 'posterior', 'contrast'):
            np.testing.assert_allclose(scores[k], expected)
        np.testing.assert_allclose(scores['midpoint'], .5*expected)

    def test_pair_reversal_and_duplicate_have_no_order_signal(self):
        d = torch.tensor([[1., 2.], [-1., -2.], [0., 0.]])
        x = torch.ones(3, 1)
        score = log_odds(d, x, torch.tensor([[.5], [.75]]))
        torch.testing.assert_close(score, torch.tensor([2., -2., 0.]))
        held = np.array([False, True, True])
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            fit(d, x, held, held)

    def test_changes_and_advantage_use_only_this_seats_unfinished_history(self):
        np.testing.assert_allclose(path(np.array([.3, .4]), 1.),
                                   [[.58, .7, .1, .7, .7, .7], [.6]*6])
        np.testing.assert_allclose(path(np.array([.25]), -1.), [[-1.25]*6])


if __name__ == '__main__':
    unittest.main()
