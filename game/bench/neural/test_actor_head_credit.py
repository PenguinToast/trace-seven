from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_head_credit import scores, squares
from paired_credit import History


class ProjectionTest(unittest.TestCase):
    def test_action_score_is_the_actual_final_weight_derivative(self):
        # Padded moves have arbitrary inputs but zero derivative.
        inputs = torch.tensor([[[.6, -.8], [-.4, .6], [4., 7.]],
                               [[.9, .1], [3., 5.], [9., 11.]]], dtype=torch.float64)
        weight = torch.tensor([.4, .1], requires_grad=True, dtype=torch.float64)
        mask = torch.tensor([[False, False, True], [False, True, True]])
        logits = (inputs @ weight).masked_fill(mask, -torch.inf)
        picks = [1, 0]
        expected = torch.stack([torch.autograd.grad(logits[i].log_softmax(0)[pick], weight,
                                                     retain_graph=True)[0] for i, pick in enumerate(picks)])
        torch.testing.assert_close(scores(inputs, logits.softmax(1), picks), expected)

    def test_cancel_opposing_updates_only_within_same_game_and_seat(self):
        g = History(np.zeros(2), np.zeros(2), np.arange(2), np.ones(2), np.ones(2), 1)
        # With zero values, the two advantages are .8 and 1.
        sample = np.array([[1., 0.], [-.8, 0.]])
        step, game = squares(g, sample, dict(own=np.zeros(3), gap=np.zeros(3), joint=np.zeros(3)))
        np.testing.assert_allclose(step, 1.28)
        np.testing.assert_allclose(game, 0., atol=1e-15)
        with self.assertRaises(ValueError):
            squares(g, sample[:1], {})
