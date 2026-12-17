"""Runner main-action support, including the softmax saturation case."""
import unittest

import torch
from learning import runner_exploration


class ExplorationTest(unittest.TestCase):
    def test_duplicate_targets_split_a_kind_and_neglected_moves_still_receive_gradient(self):
        state = torch.zeros(1, 48, dtype=torch.int32)
        state[0, :4] = torch.tensor([1, 1, 4, 2])
        actions = torch.zeros(1, 4, 36, dtype=torch.int32)
        actions[0, :, 1] = torch.tensor([8, 4, 4, 0])
        scores = torch.tensor([[-120., 0., 0., -1.]], requires_grad=True)
        logp = scores.masked_fill(actions[:, :, 1] == 0, -torch.inf).log_softmax(-1)
        cost, stats = runner_exploration(state, actions, logp, torch.ones(1), 128)
        self.assertTrue(torch.isfinite(cost))
        self.assertFalse(stats.requires_grad)
        cost.backward()
        torch.testing.assert_close(scores.grad, torch.tensor([[-.5, .25, .25, 0.]]))
        self.assertEqual(stats[[0, 2, 3, 4, 5]].tolist(), [1., 1., 0., 1., 1.])

    def test_ignore_corp_run_opponent_turn_submenu_padding_and_inactive_rows(self):
        state = torch.zeros(7, 48, dtype=torch.int32)
        state[:, :4] = torch.tensor([1, 1, 2, 2])
        state[0, 0] = 0
        state[1, 24] = 8
        state[2, 1] = 0
        state[3, 3] = 3
        actions = torch.zeros(7, 2, 36, dtype=torch.int32)
        actions[:, :, 1] = torch.tensor([9, 1])
        actions[3, 0, 1] = 115
        actions[4] = 0
        scores = torch.tensor([[0., 1.]]*7, requires_grad=True)
        logp = scores.masked_fill(actions[:, :, 1] == 0, -torch.inf).log_softmax(-1)
        cost, stats = runner_exploration(state, actions, logp, torch.tensor([1.,1.,1.,1.,0.,0.,1.]), 128)
        self.assertEqual(stats[0], 1)
        self.assertEqual(stats[2], 1)
        cost.backward()
        torch.testing.assert_close(scores.grad[:6], torch.zeros(6, 2))
        self.assertTrue(scores.grad[6, 0] < 0)
