"""CPU checks for legal move projections, dense attention and packed PPO readout."""
from contextlib import ExitStack
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import update
from resident import Resident
from test_belief_loss import SPEC
from test_board_projection import model, trajectories


def rollout():
    # Previous moves, linked servers, unequal menus, a selected last action,
    # terminal singletons repeated for padding and both players' GRU states.
    seqs, blocks = trajectories()
    for seq in seqs:
        for row in seq.rows:
            moves = row[52+32*int(row[0]):-int(row[0])].reshape(-1, 36)
            moves[1:, 0] = 2  # Duplicate designs and genuine legal zero IDs.
            if len(moves) > 3:
                moves[2, 2:4] = 0
    return seqs, blocks


class MovePackingTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        self.seqs, self.blocks = rollout()
        self.cache = Resident(self.seqs, SPEC, 3, 'cpu', pack_readout=True)
        self.inputs, self.hidden, _, self.selected, *_, self.labels = self.cache.gather(self.blocks, 3, True)
        self.layout = self.cache.readout_layout(self.blocks, self.inputs[2].size(1))

    def test_only_real_moves_projected_but_full_attention_and_all_heads_preserved(self):
        net = model()
        net.configure_actions(kind_balance=.25)
        net.enable_action_attention()
        with torch.no_grad():
            net.action_attention.out.weight.normal_(0, .01)
        _, board, actions = self.inputs
        n, width = actions.shape[:2]
        live = len(self.layout[0])
        self.assertLess(live, n * width)
        self.assertEqual(live, int(actions[:, :, 1].count_nonzero()))
        self.assertTrue((self.labels >= 0).any())

        def derivatives(layout):
            net.zero_grad(set_to_none=True)
            h = self.hidden.clone().requires_grad_()
            result = net(*self.inputs, h, selected=self.selected, return_chosen=True, readout_layout=layout)
            logits, value, belief, final, effects, chosen = result
            self.assertTrue(torch.equal(logits.isneginf(), actions[:, :, 1] == 0))
            logp = logits.log_softmax(1).gather(1, self.selected[:, None])
            score = logp.mean() + belief[self.labels >= 0].mean()
            (score + sum(t.square().mean() for t in (value, final, effects, chosen))).backward()
            grads = {k: p.grad for k, p in net.named_parameters()}
            for field in ('option.weight', 'source.weight', 'target.weight', 'effects.1.weight',
                          'prior.weight', 'action_attention.out.weight'):
                self.assertGreater(grads[field].abs().sum().item(), 0)
            return tuple(x.detach() for x in result), h.grad, grads

        dense = derivatives(None)
        net.configure_move_packing(True)
        seen = {}
        with ExitStack() as hooks:
            for name in ('option', 'source', 'target', 'readout.ff', 'readout.query', 'blocks.0.kv'):
                hooks.enter_context(net.get_submodule(name).register_forward_pre_hook(
                    lambda _, args, key=name: seen.update({key: tuple(args[0].shape[:-1])})))
            actual = derivatives(self.layout)
        self.assertEqual(seen, {'option': (live,), 'source': (live,), 'target': (live,),
                                'readout.ff': (live,), 'readout.query': (n, width),
                                'blocks.0.kv': (n, board.size(1) + width)})
        torch.testing.assert_close(actual, dense, rtol=1e-5, atol=2e-6)
        changed = net(*self.inputs, self.hidden, selected=torch.zeros_like(self.selected),
                      return_chosen=True, readout_layout=self.layout)
        torch.testing.assert_close(changed[:4], actual[0][:4], rtol=0, atol=0)
        self.assertFalse(torch.equal(changed[-1], actual[0][-1]))

    def test_two_ppo_updates_with_catalogue_padding_and_no_server_fallback(self):
        net = model()
        net.config.pop('server_context')
        net.configure_indexing('padding')
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6)
        trial, other = deepcopy((net, opt))
        trial.configure_move_packing(True)
        regular = Resident(self.seqs, SPEC, 3, 'cpu', beliefs=False)
        packed = Resident(self.seqs, SPEC, 3, 'cpu', beliefs=False, pack_readout=True)
        for blocks in (self.blocks, self.blocks[::-1]):
            ref = update(net, opt, blocks, 3, True, False, resident=regular)
            got = update(trial, other, blocks, 3, True, False, resident=packed)
            torch.testing.assert_close(got, ref, atol=2e-6, rtol=1e-5)
            torch.testing.assert_close([p.grad for p in trial.parameters()], [p.grad for p in net.parameters()],
                                       atol=2e-7, rtol=1e-5)
            torch.testing.assert_close(trial.state_dict(), net.state_dict(), atol=2e-6, rtol=1e-5)
            torch.testing.assert_close(other.state_dict(), opt.state_dict(), atol=2e-8, rtol=1e-5)

    def test_local_references_never_wrap_or_cross_observations(self):
        net = model()
        net.configure_move_packing(True)
        state, board, actions = self.inputs
        for server in (True, False):
            net.config['server_context'] = server
            for field in (2, 3):
                for bad in (-1, board.size(1) + 1):
                    changed = actions.clone()
                    changed[2, 0, field] = bad
                    with self.subTest(server=server, field=field, value=bad), self.assertRaises((IndexError, RuntimeError)):
                        net(state, board, changed, self.hidden, readout_layout=self.layout)

    def test_invalid_design_id_cannot_alias_a_padding_bucket(self):
        net = model()
        net.configure_indexing('padding')
        net.configure_move_packing(True)
        state, board, actions = self.inputs
        for bad in (-1, len(net.design.weight)):
            changed = actions.clone()
            changed[2, 0, 0] = bad
            with self.subTest(value=bad), self.assertRaises(IndexError):
                net(state, board, changed, self.hidden, readout_layout=self.layout, compute_belief=False)

    def test_opt_in_requires_layout_only_for_training_and_can_be_cleared(self):
        net = model()
        config = dict(net.config)
        dense = net(*self.inputs, self.hidden)
        net.configure_move_packing(True)
        self.assertEqual(net.config, config)
        with self.assertRaisesRegex(ValueError, 'readout layout'):
            net(*self.inputs, self.hidden)
        for context in (torch.no_grad, torch.inference_mode):
            with context():
                torch.testing.assert_close(net(*self.inputs, self.hidden), dense, rtol=0, atol=0)
        torch.testing.assert_close(net.eval()(*self.inputs, self.hidden), dense, rtol=0, atol=0)
        net.train()
        net.configure_move_packing(False)
        torch.testing.assert_close(net(*self.inputs, self.hidden), dense, rtol=0, atol=0)


if __name__ == '__main__':
    unittest.main()
