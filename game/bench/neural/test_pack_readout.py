"""The fast path only removes unused belief activations and padding queries."""
from copy import deepcopy
import unittest

import numpy as np
import torch

from learning import credit, update
from resident import Resident
from test_belief_loss import SPEC, learner, seat


def rollout():
    corp, runner = seat(0), seat(1)
    # One genuinely wide menu, with a selected last move and board pointers.
    row = runner.rows[1]
    moves = np.tile(row[180:-4].reshape(-1, 36), (5, 1))
    moves[:, 2:4] = [4, 3]
    moves[:, 5] = np.arange(len(moves))
    runner.rows[1] = np.concatenate((row[:180], moves.ravel(), row[-4:]))
    runner.rows[1][1:3] = [len(moves), len(moves) - 1]
    runner.behavior[1] = (-np.log(len(moves)), *runner.behavior[1][1:])
    # A terminal singleton repeated for two tail pads, and a nonterminal
    # singleton in the other trajectory that still trains the effect head.
    corp.rows.pop()
    corp.behavior.pop()
    for s in (corp, runner):
        credit(s, .8, .95)
    return [corp, runner], [(runner, 3), (corp, 0), (runner, 0), (corp, 3)]


class PackedReadoutTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_scores_selected_features_and_hidden_match_dense_on_both_sides(self):
        seqs, blocks = rollout()
        cache = Resident(seqs, SPEC, 3, 'cpu', pack_readout=True)
        (state, board, actions), hidden, targets, answer, _, effects, _ = cache.gather(blocks, 3, True)
        layout = cache.readout_layout(blocks, actions.size(1))
        live, starts = layout
        self.assertTrue(torch.equal(live, (actions[:, :, 1] != 0).flatten().nonzero().flatten()))
        self.assertTrue(torch.equal(live[starts + answer], torch.arange(len(answer)) * 15 + answer))
        self.assertEqual(int(targets[:, 1].sum()), 9)
        self.assertTrue(effects[0])
        self.assertFalse(effects[-3:].any())
        net, _ = learner()
        net.configure_actions(server_context=True, kind_balance=.25)
        dense = net(state, board, actions, hidden, selected=answer, return_chosen=True)
        counts = []
        with net.readout.ff.register_forward_pre_hook(lambda m, x: counts.append(len(x[0]))):
            packed = net(state, board, actions, hidden, selected=answer, return_chosen=True,
                         readout_layout=layout)
        self.assertEqual(counts, [len(live)])
        self.assertLess(len(live), actions.size(0) * actions.size(1))
        torch.testing.assert_close(dense, packed, atol=2e-6, rtol=1e-5)
        self.assertTrue(torch.equal(packed[0].isneginf(), actions[:, :, 1] == 0))
        for i in (1, 2, 3):  # value, belief and GRU output precede compaction
            self.assertTrue(torch.equal(dense[i], packed[i]))
        self.assertTrue(torch.isfinite(packed[-1][0]).all())

    def test_skip_unused_belief_is_exact_even_after_prior_supervision(self):
        seqs, blocks = rollout()
        a, oa = learner()
        resident = Resident(seqs, SPEC, 3, 'cpu')
        update(a, oa, blocks, 3, True, False, beliefs=True, resident=resident)
        b, ob = deepcopy((a, oa))
        lean = Resident(seqs, SPEC, 3, 'cpu', beliefs=False)
        self.assertIsNone(lean.labels)
        with self.assertRaisesRegex(ValueError, 'labels were not staged'):
            lean.gather(blocks, 3, True)
        # Simulate the old forward path without ever using its belief output.
        def old(module, args, kwargs):
            kwargs['compute_belief'] = True
        a.register_forward_pre_hook(old, with_kwargs=True)
        calls = []
        b.belief.register_forward_hook(lambda *_: calls.append(1))
        for _ in range(2):
            ref = update(a, oa, blocks, 3, True, False, beliefs=False, resident=resident)
            got = update(b, ob, blocks, 3, True, False, beliefs=False, resident=lean)
            self.assertEqual(calls, [])
            self.assertTrue(torch.equal(ref, got))
            torch.testing.assert_close(a.state_dict(), b.state_dict(), rtol=0, atol=0)
            torch.testing.assert_close(oa.state_dict(), ob.state_dict(), rtol=0, atol=0)
            self.assertTrue(all(p.grad is None for p in b.belief.parameters()))

    def test_ppo_gradients_and_moments_with_unequal_menus_and_partial_tails(self):
        seqs, blocks = rollout()
        for beliefs in (False, True):
            a, oa = learner()
            # Use the native compact run's actual step size. Reordering
            # zero gradients in the per-side logit bias can change AdamW's
            # update near its epsilon, even though log_softmax cancels it.
            for group in oa.param_groups:
                group['lr'] = 3e-6
            b, ob = deepcopy((a, oa))
            cache = Resident(seqs, SPEC, 3, 'cpu', beliefs=beliefs, pack_readout=True)
            for group in (blocks, blocks[::-1]):
                ref = update(a, oa, group, 3, True, False, beliefs=beliefs)
                got = update(b, ob, group, 3, True, False, beliefs=beliefs, resident=cache)
                torch.testing.assert_close(ref, got, atol=2e-6, rtol=1e-5)
                for (key, p), q in zip(a.named_parameters(), b.parameters(), strict=True):
                    with self.subTest(param=key):
                        torch.testing.assert_close(p.grad, q.grad, atol=2e-7, rtol=1e-5)
                torch.testing.assert_close(a.state_dict(), b.state_dict(), atol=2e-6, rtol=1e-5)
                torch.testing.assert_close(oa.state_dict(), ob.state_dict(), atol=2e-8, rtol=1e-5)


if __name__ == '__main__':
    unittest.main()
