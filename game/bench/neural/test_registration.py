"""Training-only sharing must not mix registrations or change the attention mask."""
from copy import deepcopy
import sys
from pathlib import Path
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import update
from resident import Resident
from test_belief_loss import SPEC, learner
from test_pack_readout import rollout


class RegistrationTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_only_unchanging_unlinked_registration_tokens_can_be_shared(self):
        for row, slot, field, value in [(4, 0, 4, 2), (2, 3, 21, 1), (0, 1, 20, 4), (1, 0, 1, 16)]:
            seqs, _ = rollout()
            seqs[1].rows[row][52 + slot * 32 + field] = value
            with self.subTest(row=row), self.assertRaisesRegex(ValueError, 'registration|Registration'):
                Resident(seqs, SPEC, 3, 'cpu', share_registration=True)
        # Even a constant link to a changing live piece rules out sharing.
        seqs, _ = rollout()
        for row in seqs[0].rows:
            row[52+20] = 4
        with self.assertRaisesRegex(ValueError, 'Linked'):
            Resident(seqs, SPEC, 3, 'cpu', share_registration=True)

    def test_both_lists_live_links_mixed_lengths_and_all_heads_keep_their_gradients(self):
        seqs, blocks = rollout()
        for i, seq in enumerate(seqs):
            for j, row in enumerate(seq.rows):
                # Distinguish the two games. The second has one more static
                # entry. It must stay in the per-step suffix, at address 3.
                board = row[52:180].reshape(4, 32)
                board[0, 4] = i+1
                board[1, 4] = 3-i
                board[3, 4] = j
                if i:
                    board[2, :2] = [2, 2]
                    board[3, 21] = 0
        cache = Resident(seqs, SPEC, 3, 'cpu', share_registration=True)
        width = cache.shared_registration
        self.assertEqual(width, 2)
        inputs, hidden, _, answer, *_ = cache.gather(blocks, 3, True)
        net, _ = learner()
        net.configure_actions(server_context=True, kind_balance=.25)
        net.enable_action_attention()
        with torch.no_grad():
            net.action_attention.out.weight.fill_(.01)
        def derivatives(size):
            net.zero_grad(set_to_none=True)
            h = hidden.clone().requires_grad_()
            out = net(*inputs, h, selected=answer, return_chosen=True, registered=size)
            logits, *heads = out
            self.assertTrue(torch.equal(logits.isneginf(), inputs[2][:, :, 1] == 0))
            (logits.log_softmax(1).gather(1, answer[:, None]).mean() +
             sum(head.square().mean() for head in heads)).backward()
            return [v.detach() for v in out], h.grad, {k: p.grad for k, p in net.named_parameters()}
        before = derivatives(0)
        seen = []
        with net.blocks[0].kv.register_forward_pre_hook(lambda _, args: seen.append(args[0].shape[:2])):
            after = derivatives(width)
        self.assertEqual(seen, [(12, 4-2+15), (4, 2)])
        torch.testing.assert_close(before, after, rtol=1e-4, atol=2e-6)
        self.assertGreater(after[2]['design.weight'][3].abs().sum().item(), 0)
        with self.assertRaises(ValueError):
            net.eval()(*inputs, hidden, registered=width)

    def test_cloned_ppo_batches_include_the_same_choices_and_targets(self):
        seqs, blocks = rollout()
        net, opt = learner()
        for mode in ('dense', 'padding', 'embedding'):
            results = []
            for enabled in (False, True):
                cache = Resident(seqs, SPEC, 3, 'cpu', beliefs=False, share_registration=enabled)
                model, optimizer = deepcopy((net, opt))
                model.configure_indexing(mode)
                stats = update(model, optimizer, blocks, 3, True, False, resident=cache)
                results.append((stats, [p.grad for p in model.parameters()]))
            torch.testing.assert_close(*results, rtol=1e-4, atol=2e-6)
