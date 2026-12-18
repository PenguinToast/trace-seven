"""Packed board projections must preserve dense, recurrent FP32 PPO semantics."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import update
from model import Policy
from resident import Resident
from test_belief_loss import SPEC
from test_pack_readout import rollout


def trajectories():
    # Mixed seats, shuffled blocks, a wide menu and singleton tails. Reuse
    # the first two registration rows, but the server at 3 and host at 4
    # must each receive only their own observation's changing attachments.
    sequences, blocks = rollout()
    for side, seq in enumerate(sequences):
        for step, row in enumerate(seq.rows):
            size = 9 + step % 2
            board = np.zeros((size, 32), dtype=np.int16)
            board[:4] = row[52:180].reshape(4, 32)
            board[4:6, :2] = [2, 17]
            board[4:6, 20:22] = [4, 3]
            board[4, 6] = 2 * step + side
            board[6:8, 1] = 7
            # A hidden card changes position. Mark its last visible field
            # so that interning only by zone or design loses information.
            address = 7 + step % 2
            board[address - 1, 31] = 3
            board[8, [1, 3]] = [22, 4]  # previous move
            if size == 10:
                board[9] = board[address - 1]  # attention multiplicity
            actions = row[180:-4].reshape(-1, 36)
            actions[0, 1:4] = [5, 4, 0]  # implicit server through the host
            if len(actions) > 1:
                actions[1, 2:4] = [address, 4]
            if len(actions) > 2:
                actions[-1, 2:4] = [5, address]
            labels = np.full(size, -1, dtype=np.int16)
            labels[address - 1] = step % 2
            seq.rows[step] = np.concatenate((row[:52], board.ravel(), actions.ravel(), labels))
            seq.rows[step][0] = size
    return sequences, blocks


def model():
    torch.manual_seed(41)
    return Policy(SPEC, width=16, depth=3, mechanics=True, server_context=True)


class BoardProjectionTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_repeated_slots_masks_recurrence_and_every_parameter_gradient(self):
        sequences, blocks = trajectories()
        cache = Resident(sequences, SPEC, 3, 'cpu', beliefs=False, share_board=True)
        inputs, hidden, targets, selected, *_ = cache.gather(blocks, 3, False)
        _, board, actions = inputs
        self.assertEqual(int(targets[:, 1].sum()), 9)
        self.assertTrue((board[:, :, 1] == 0).any())
        self.assertTrue((actions[:, :, 1] == 0).any())
        layout = cache.board_layout(blocks, board.size(1))
        packed, inverse = layout
        self.assertLess(packed.size(1), int(board[:, :, 1].count_nonzero()))
        self.assertTrue(torch.equal(inverse.view(board.shape[:2]) == 0, board[:, :, 1] == 0))
        net = model()

        def derivatives(layout):
            net.zero_grad(set_to_none=True)
            h = hidden.clone().requires_grad_()
            logits, value, belief, final, effects, chosen = net(
                *inputs, h, selected=selected, return_chosen=True, compute_belief=False, board_layout=layout)
            self.assertIsNone(belief)
            self.assertTrue(torch.equal(logits.isneginf(), actions[:, :, 1] == 0))
            selected_logp = logits.log_softmax(1).gather(1, selected[:, None])
            heads = value, final, effects, chosen
            (selected_logp.mean() + sum(x.square().mean() for x in heads)).backward()
            grads = {name: p.grad for name, p in net.named_parameters()}
            self.assertGreater(grads['send.0.weight'].abs().sum().item(), 0.)
            self.assertGreater(grads['design.weight'][0].abs().sum().item(), 0.)
            return [x.detach() for x in (logits, *heads)], h.grad, grads

        dense = derivatives(None)
        for mode in ('dense', 'padding'):
            with self.subTest(indexing=mode):
                net.configure_indexing(mode)
                calls = []
                with net.blocks[2].kv.register_forward_pre_hook(lambda _, x: calls.append(x[0].shape[:2])):
                    actual = derivatives(layout)
                self.assertEqual(calls, [actions.shape[:2], packed.shape[:2]])
                torch.testing.assert_close(actual, dense, rtol=1e-5, atol=2e-6)

    def test_one_ppo_update_uses_packed_pieces_and_preserves_adamw_state(self):
        sequences, blocks = trajectories()
        reference = model()
        reference.configure_indexing('padding')
        results = []
        for share in (False, True):
            cache = Resident(sequences, SPEC, 3, 'cpu', beliefs=False, share_board=share)
            net = deepcopy(reference)
            opt = torch.optim.AdamW(net.parameters(), lr=3e-6)
            projected = []
            with net.piece.register_forward_pre_hook(lambda _, x: projected.append(x[0].shape[:2])):
                stats = update(net, opt, blocks, 3, True, False, kl_penalty=.2, resident=cache)
            self.assertEqual(len(projected), 1)
            self.assertEqual(projected[0][0], 1 if share else len(blocks) * 3)
            self.assertFalse(torch.equal(net.piece.weight, reference.piece.weight))
            self.assertTrue(all(p.grad is None for p in net.belief.parameters()))
            results.append((stats, {k: p.grad for k, p in net.named_parameters()}, net.state_dict(), opt.state_dict()))
        for name, a, b, atol in zip(('metrics', 'gradients', 'weights', 'moments'), *results,
                                    (2e-6, 2e-7, 2e-6, 2e-8), strict=True):
            with self.subTest(component=name):
                torch.testing.assert_close(a, b, rtol=1e-5, atol=atol)

    def test_packed_projection_is_for_unshared_training_without_belief_labels(self):
        sequences, blocks = trajectories()
        cache = Resident(sequences, SPEC, 3, 'cpu', beliefs=False, share_board=True)
        inputs, hidden, *_ = cache.gather(blocks, 3, False)
        layout = cache.board_layout(blocks, inputs[1].size(1))
        net = model()
        with self.assertRaises(ValueError):
            net(*inputs, hidden, board_layout=layout, compute_belief=True)
        with self.assertRaises(ValueError):
            net(*inputs, hidden, board_layout=layout, compute_belief=False, registered=2)
        with self.assertRaises(ValueError):
            net.eval()(*inputs, hidden, board_layout=layout, compute_belief=False)


if __name__ == '__main__':
    unittest.main()
