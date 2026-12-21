"""E910. Weighted action features must exclude padding and stop score gradients."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from future_residual import representation


class Representation(unittest.TestCase):
    def test_selected_displacement_from_legal_mean(self):
        x = torch.tensor([[[1.], [5.], [90.]], [[0.], [0.], [0.]]], requires_grad=True)
        logits = torch.tensor([[0., 0., 100.], [0., 0., 0.]], requires_grad=True)
        legal = torch.tensor([[True, True, False], [False, False, False]])
        for split, residual in ((False, 0.), (True, 2.)):
            got = representation(x, x[:, 1], logits, legal, split=split)
            torch.testing.assert_close(got, torch.tensor([[3., residual], [0., 0.]]))
        got[0, 1].backward()
        self.assertIsNone(logits.grad)
        torch.testing.assert_close(x.grad[..., 0], torch.tensor([[-.5, .5, 0.], [0., 0., 0.]]))

    def test_order_invariance_and_nonuniform_probabilities(self):
        x = torch.tensor([[[0., 1.], [1., 0.]]])
        logits = torch.tensor([[.25, .75]]).log()
        legal = torch.ones_like(logits, dtype=torch.bool)
        expected = torch.tensor([[.75, .25, .25, -.25]])
        for order in ([0, 1], [1, 0]):
            got = representation(x[:, order], x[:, 1], logits[:, order], legal, split=True)
            torch.testing.assert_close(got, expected)
