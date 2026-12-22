"""Checks on the information boundary and gradients in the Runner forecast study."""
from copy import deepcopy
import unittest

import numpy as np
import torch

import turn_resources as t


class Forecast(unittest.TestCase):
    def test_visible_links_ignore_action_choice_ids_and_unlinked_pieces(self):
        row = np.zeros(52+2*33+2*36, np.int16)
        row[:5] = [2, 2, 0, 0, 1]
        row[-2:] = -1
        board = row[52:116].reshape(2, 32)
        board[:, :3] = [[332, 14, 2], [0, 15, 3]]
        moves = row[116:-2].reshape(2, 36)
        moves[:, :4] = [[172, 1, 0, 1], [470, 2, 1, 0]]
        _, x = t.menu.capture.links(row)
        self.assertEqual(x[0, -19], 14)
        self.assertFalse(x[1, -19:].any())
        row[2] = 1
        board[1] = 17
        board[0, 0] = 10
        moves[:, 0] = 5
        np.testing.assert_equal(t.menu.capture.links(row)[1], x)
        row[-1] = 0
        with self.assertRaises(ValueError):
            t.menu.capture.links(row)
        row[-1] = -1
        moves[0, 3] = 3
        with self.assertRaises(ValueError):
            t.menu.capture.links(row)

    def test_distinct_turns_skip_empty_rounds_and_stop_at_game_end(self):
        grid = t.successors([1, 1, 1, 1, 1, 2, 2], [1, 1, 3, 3, 4, 1, 2])
        np.testing.assert_equal(grid, [[2, 4], [2, 4], [4, -1], [4, -1], [-1, -1], [6, -1], [-1, -1]])

    def test_held_resources_cannot_change_training_scale(self):
        x = torch.arange(6).float()[:, None]
        game = [1, 1, 1, 2, 2, 2]
        turns = [1, 2, 4, 1, 3, 4]
        fit = torch.arange(3)
        y, seen, scale = t.targets(game, turns, x, fit)
        x[4] = 100
        z, _, other = t.targets(game, turns, x, fit)
        torch.testing.assert_close(scale, other)
        torch.testing.assert_close(y[:3], z[:3])
        self.assertFalse(y[~seen].any())

    def test_detached_probe_learns_without_affecting_trunk(self):
        torch.manual_seed(73)
        z = torch.randn(4, 192+t.menu.WIDTH)
        z[:, 192:] = 0.
        target = t.atoms.encode(torch.tensor([0., 1., -.34, 2.]))
        net = t.Resources(z.size(1), target.sum(0))
        with torch.no_grad():
            net.output.weight.normal_()
            net.resources.normal_()
        main, probe, joint = [deepcopy(net) for _ in range(3)]
        loss = -(target*main(z, z).log_softmax(-1)).sum(-1).mean()
        loss.backward()
        aux = torch.ones(4, 2, len(t.FIELDS))
        for model, share in [(probe, False), (joint, True)]:
            t.objective(model, z, z, target, aux, torch.ones(4, 2, dtype=torch.bool), share).backward()
        for a, b in zip(main.parameters(), probe.parameters(), strict=True):
            if a.grad is not None:
                torch.testing.assert_close(a.grad, b.grad, atol=0, rtol=0)
        self.assertTrue(probe.resources.grad.abs().sum() > 0)
        self.assertFalse(torch.equal(joint.context.weight.grad, main.context.weight.grad))


if __name__ == '__main__':
    unittest.main()
