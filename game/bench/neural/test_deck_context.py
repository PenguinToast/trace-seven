"""Separate registered deck pooling in v2 Scratch."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy
from relations import RegisteredDeckContext
from test_relations import SPEC, sample


class DeckTest(unittest.TestCase):
    def test_weight_by_design_or_printed_copies_only_on_each_registration(self):
        pieces = torch.tensor([[[2., 4.], [6., 8.], [3., 1.], [400., 800.], [12., 22.]]], requires_grad=True)
        board = torch.zeros(1, 5, 32, dtype=torch.int32)
        board[0, :, 1] = torch.tensor([1, 1, 2, 7, 0])
        board[0, :, 4] = torch.tensor([3, 1, 2, 40, 10])
        for mode, corp in [('copies', [3., 5.]), ('designs', [4., 6.])]:
            head = RegisteredDeckContext(2, mode)
            result = head.pool(pieces, board)
            torch.testing.assert_close(result, torch.tensor([[corp, [3., 1.]]]))
            order = [1, 3, 0, 4, 2]
            torch.testing.assert_close(head.pool(pieces[:, order], board[:, order]), result)
            grad, = torch.autograd.grad(result.sum(), pieces)
            self.assertEqual(grad[:, 3:].count_nonzero(), 0)
            self.assertEqual(head.pool(pieces, torch.zeros_like(board)).count_nonzero(), 0)

    def test_full_and_shared_prefix_preserve_both_lists_and_previous_policy(self):
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(91)
            state, board, actions, hidden = sample()
            board[:, :2, 4] = torch.tensor([2, 1])
            net = Policy(SPEC, width=16, depth=2)
            baseline = net(state, board, actions, hidden)
            for mode in ('designs', 'copies'):
                from copy import deepcopy
                fork = deepcopy(net)
                fork.enable_relation_attention(mode)
                out = fork(state, board, actions, hidden)
                torch.testing.assert_close(out, baseline, atol=0, rtol=0)
                out[1].square().sum().backward()
                self.assertGreater(fork.relation.out.weight.grad.norm(), 0)
                self.assertEqual(fork.relation.mix.weight.grad.count_nonzero(), 0)
                torch.nn.init.normal_(fork.relation.out.weight)
                fork.zero_grad()
                activated = fork(state, board, actions, hidden)
                self.assertFalse(torch.equal(activated[1], baseline[1]))
                # Only part of the public registration is shared. The Runner
                # list is still in the unshared tail on every observation.
                shared = fork(state, board, actions, hidden, registered=1)
                torch.testing.assert_close(shared, activated, atol=1e-6, rtol=1e-5)
                shared[1].sum().backward()
                self.assertGreater(fork.relation.mix.weight.grad.norm(), 0)


if __name__ == '__main__':
    unittest.main()
