"""Exercise both address channels and the optional per-seat history row."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import update
from pointer_read import configure, lookup, previous
from resident import Resident
from test_belief_loss import SPEC, learner
from test_index import examples
from test_pack_readout import rollout


class PointerReadTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def exact(self, left, right):
        torch.testing.assert_close(left, right, rtol=0, atol=0)

    def test_nulls_do_not_send_gradients_to_the_first_row_and_no_pointer_can_spill(self):
        x = torch.arange(24.).view(2, 3, 4).requires_grad_()
        addresses = torch.tensor([[1, 0, 1, 3], [0, 0, 0, 0]])
        y = lookup(x, addresses)
        self.exact(y, F.pad(x, (0, 0, 1, 0)).gather(1, addresses[:, :, None].expand_as(y)))
        y.sum().backward()
        self.exact(x.grad, torch.tensor([[2., 0., 1.], [0., 0., 0.]])[:, :, None].expand_as(x))
        for bad in (-1, 4):
            addresses[0, 0] = bad
            with self.assertRaises((IndexError, RuntimeError)):
                lookup(x, addresses)
        with self.assertRaises((IndexError, RuntimeError)):
            previous(x, torch.tensor([[True, True, False], [False, False, False]]))

    def test_zero_first_middle_and_last_history_forward_and_reverse_rounding(self):
        for width in (1, 6):
            mask = torch.eye(width + 1, width, dtype=torch.bool)
            x = (torch.arange((width + 1) * width * 16).view(width + 1, width, 16) / 31).requires_grad_()
            for amp in (False, True):
                with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                    old = mask[:, None].float() @ x
                    new = previous(x, mask)
                self.exact(new, old)
                weight = torch.arange(old.numel()).reshape_as(old) / 41
                self.exact(torch.autograd.grad(new, x, weight), torch.autograd.grad(old, x, weight))

    def test_each_layer_and_hidden_gradient_through_repeated_and_overlapping_pointers(self):
        (state, board, actions), selected = examples()
        board[:2, -1, 3] = 4
        actions[0, 2, 3] = 2
        net, _ = learner()
        net.configure_indexing('padding')
        net.configure_actions(server_context=True)
        for amp in (False, True):
            for mode in (None, 'pointers', 'prior', 'both'):
                with self.subTest(amp=amp, mode=mode):
                    net.zero_grad(set_to_none=True)
                    configure(net, mode)
                    hidden = torch.arange(32.).reshape(2, 16).requires_grad_()
                    with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                        out = net(state, board, actions, hidden, selected=selected, return_chosen=True,
                                  compute_belief=False)
                        logits, value, _, memory, effects, chosen = out
                        loss = (logits.log_softmax(1)[torch.arange(4), selected].sum() + value.sum()
                                + memory.sum() + effects.sum() + chosen.sum())
                    loss.backward()
                    result = tuple(x.detach() for x in out if x is not None), hidden.grad, {
                        name: p.grad for name, p in net.named_parameters()}
                    if mode is None:
                        reference = result
                        for name in ('prior.weight', 'source.weight', 'target.weight', 'send.0.weight'):
                            self.assertGreater(result[2][name].abs().sum().item(), 0)
                    else:
                        self.exact(result, reference)

    def test_two_ppo_updates_including_short_tails_and_optimizer(self):
        seqs, blocks = rollout()
        for seq in seqs:
            for row in seq.rows[1:]:
                row[52:180].reshape(4, 32)[0, 1:4] = [22, 0, 2]
        cache = Resident(seqs, SPEC, 3, 'cpu', beliefs=False)
        original, opt = learner()
        for mode in (None, 'both'):
            net, optimizer = deepcopy((original, opt))
            configure(net, mode)
            metrics = [update(net, optimizer, part, 3, True, False, beliefs=False, resident=cache)
                       for part in (blocks, blocks[::-1])]
            result = metrics, net.state_dict(), optimizer.state_dict()
            if mode is None:
                reference = result
            else:
                self.exact(result, reference)

    def test_evaluation_and_beliefs_always_use_original_readout(self):
        inputs, selected = examples()
        net, _ = learner()
        config = dict(net.config)
        with self.assertRaises(ValueError):
            configure(net, 'invalid')
        configure(net, 'both')
        self.assertEqual(net.config, config)
        self.assertNotIn('_pointer_read', net.state_dict())
        hidden = torch.zeros(2, 16)
        # Duplicate history acts as a tripwire only on the experimental path.
        inputs[1][0, 0, 1] = 22
        with self.assertRaises((IndexError, RuntimeError)):
            net(*inputs, hidden, compute_belief=False)
        net(*inputs, hidden, selected=selected, compute_belief=True)
        with torch.no_grad():
            net(*inputs, hidden, compute_belief=False)
        net.eval()(*inputs, hidden, compute_belief=False)
        configure(net, None)
        net.train()(*inputs, hidden, compute_belief=False)

    def test_do_not_silently_mix_with_another_index_or_packing_experiment(self):
        inputs, _ = examples()
        net, _ = learner()
        configure(net, 'both')
        hidden = torch.zeros(2, 16)
        inputs[1][:, :, 20:22] = 0  # valid registration prefix and packed links
        board = inputs[1].reshape(1, -1, 32)
        packed = (board, torch.arange(board.size(1)))
        for options in (dict(registered=1), dict(readout_layout=()), dict(board_layout=packed)):
            # Registration/packing have their own address interpretation.
            with self.assertRaisesRegex(ValueError, 'ordinary dense'):
                net(*inputs, hidden, compute_belief=False, **options)
        net.configure_indexing('lookup')
        with self.assertRaisesRegex(ValueError, 'ordinary dense'):
            net(*inputs, hidden, compute_belief=False)


if __name__ == '__main__':
    unittest.main()
