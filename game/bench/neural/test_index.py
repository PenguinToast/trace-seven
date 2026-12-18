"""Check row-level reductions against the original scatter/gather path."""
from copy import deepcopy
import sys
from pathlib import Path
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model
from learning import update
from resident import Resident
from test_belief_loss import SPEC, learner
from test_pack_readout import rollout


def examples():
    # Two recurrent blocks with coincident host and server indices in
    # different observations. The second block also has a padded board slot.
    state = torch.zeros(4, 48, dtype=torch.int32)
    state[2:, 0] = 1
    board = torch.zeros(4, 6, 32, dtype=torch.int32)
    board[:, :, 0] = torch.tensor([0, 1, 2, 2, 3, 1])
    board[:, :, 1] = torch.tensor([14, 16, 17, 17, 11, 22])
    board[:, :, 20] = torch.tensor([0, 0, 2, 2, 2, 0])
    board[:, :, 21] = torch.tensor([0, 1, 1, 1, 0, 0])
    board[2:, -1] = 0
    board[:, 2, 6] = torch.arange(4)
    actions = torch.zeros(4, 5, 36, dtype=torch.int32)
    actions[:, :, 1] = torch.tensor([4, 5, 7, 8, 3])
    actions[:, :, 2] = torch.tensor([0, 2, 2, 2, 5])
    actions[:, :, 3] = torch.tensor([0, 0, 1, 1, 6])
    actions[2:, 3:] = 0
    actions[3, 1:] = 0
    return (state, board, actions), torch.tensor([3, 4, 1, 0])


class IndexTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_duplicate_reads_and_writes_match_across_hidden_states_and_gradients(self):
        inputs, selected = examples()
        net, _ = learner()
        net.configure_actions(server_context=True)
        for mode in model.INDEX_MODES:
            with self.subTest(mode=mode):
                net.zero_grad(set_to_none=True)
                net.configure_indexing(mode)
                hidden = torch.arange(32, dtype=torch.float32).view(2, 16).requires_grad_()
                with patch('model._row_indices', wraps=model._row_indices) as indexed:
                    out = net(*inputs, hidden, selected=selected, return_chosen=True)
                self.assertEqual(indexed.call_count, {'members': 2, 'lookup': 2, 'both': 4}.get(mode, 0))
                logits, value, belief, memory, effects, chosen = out
                self.assertTrue(torch.equal(logits.isneginf(), inputs[2][:, :, 1] == 0))
                score = logits.log_softmax(1)[torch.arange(4), selected].sum()
                (score + value.sum() + belief.sum() + memory.sum() + effects.sum() + chosen.sum()).backward()
                grads = {k: p.grad.clone() for k, p in net.named_parameters()}
                self.assertGreater(grads['send.0.weight'].abs().sum().item(), 0)
                self.assertGreater(grads['design.weight'][0].abs().sum().item(), 0)
                if mode == 'dense':
                    expected = [x.detach() for x in out], hidden.grad, grads
                else:
                    torch.testing.assert_close(([x.detach() for x in out], hidden.grad, grads), expected,
                                               rtol=0, atol=0)

    def test_real_ppo_update_with_duplicate_links_singletons_and_padded_tails(self):
        seqs, blocks = rollout()
        for seq in seqs:
            for row in seq.rows:
                board = row[52:180].reshape(4, 32)
                board[:2, 20:22] = [4, 3]
        cache = Resident(seqs, SPEC, 3, 'cpu', beliefs=False)
        net, opt = learner()
        for mode in model.INDEX_MODES:
            with self.subTest(mode=mode):
                candidate, optimizer = deepcopy((net, opt))
                candidate.configure_indexing(mode)
                metrics = [update(candidate, optimizer, part, 3, True, False, beliefs=False, resident=cache)
                           for part in (blocks, blocks[::-1])]
                state = metrics, candidate.state_dict(), optimizer.state_dict()
                if mode == 'dense':
                    expected = state
                else:
                    torch.testing.assert_close(state, expected, rtol=0, atol=0)

    def test_local_indices_cannot_spill_into_adjacent_observation(self):
        net, _ = learner()
        net.configure_indexing('both')
        for tensor, batch, field, value in [(1, 0, 20, 7), (1, 0, 21, 7), (2, 0, 3, 7), (2, 2, 2, -1)]:
            inputs, _ = examples()
            inputs[tensor][batch, 0, field] = value
            with self.subTest(tensor=tensor, field=field), self.assertRaises((IndexError, RuntimeError)):
                net(*inputs, torch.zeros(2, 16))

    def test_padding_spreads_across_rows_without_masking_live_zero_ids(self):
        net, _ = learner()
        inputs, selected = examples()
        # Cross the bucket boundary. Include actual hidden cards, legal
        # cash actions without a print, and real board and action padding.
        state, board, actions = (x.repeat_interleave(33, dim=0) for x in inputs)
        board[:, 1, 0] = 0
        actions[:, 0, 1] = 1
        selected = selected.repeat_interleave(33)
        hidden = torch.zeros(len(state), net.width)
        for mode in ('dense', 'padding'):
            net.configure_indexing(mode)
            net.zero_grad(set_to_none=True)
            logits, values, _, _ = net(state, board, actions, hidden, compute_belief=False)
            logp = logits.log_softmax(-1).gather(1, selected[:, None])
            (values.sum() + logp.sum()).backward()
            grads = {k: p.grad.clone() for k, p in net.named_parameters() if p.grad is not None}
            self.assertGreater(grads['design.weight'][0].abs().sum().item(), 0)
            result = logits.detach(), values.detach(), grads
            if mode == 'dense':
                expected = result
            else:
                torch.testing.assert_close(result, expected, rtol=0, atol=0)
        for tensor in (board, actions):
            tensor[0, 0, 0] = len(net.design.weight)
            with self.assertRaises(IndexError):
                net(state, board, actions, hidden, compute_belief=False)
            tensor[0, 0, 0] = 0

    def test_eval_and_no_grad_keep_the_dense_path_and_model_config(self):
        inputs, _ = examples()
        net, _ = learner()
        config = dict(net.config)
        self.assertEqual(net._index_mode, 'dense')
        net.configure_indexing('both')
        self.assertEqual(config, net.config)
        with patch('model._row_indices', side_effect=AssertionError('Training-only indexing')):
            with torch.no_grad():
                net(*inputs, torch.zeros(2, 16))
            net.eval()(*inputs, torch.zeros(2, 16))
        with self.assertRaises(ValueError):
            net.configure_indexing('invalid')


if __name__ == '__main__':
    unittest.main()
