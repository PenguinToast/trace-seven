"""CPU checks for the optional per-move registration and board reads."""
from pathlib import Path
import sys
import tempfile
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import ActionAttention, HISTORY_PROFILE, Policy, batch_rows, load, save
from native import native_optimizer
from resident import Resident
from test_belief_loss import SPEC, seat
from test_pack_readout import rollout


COMPACT = dict(SPEC, profile=HISTORY_PROFILE + '-pass')


def optimizer(net):
    return native_optimizer(net, 3e-6, 3e-4)


class ActionAttentionTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        torch.manual_seed(93)

    def test_neutral_start_keeps_sampling_and_observation_history_exact(self):
        rows = [r for side in (0, 1) for r in seat(side).rows]
        hidden = torch.randn(2, 16)
        for spec in (SPEC, COMPACT):
            net = Policy(spec, width=16, depth=2).eval()
            self.assertIsNone(net.action_attention)
            self.assertNotIn('action_attention', net.config)
            params = list(net.parameters())
            inputs = batch_rows(rows, 'cpu', spec)
            with torch.inference_mode():
                original = net(*inputs, hidden)
            before = torch.get_rng_state()
            net.enable_action_attention()
            head = net.action_attention
            net.enable_action_attention()
            self.assertIs(head, net.action_attention)
            self.assertFalse(head.training)
            self.assertTrue(torch.equal(before, torch.get_rng_state()))
            self.assertEqual(list(net.parameters()), params + list(head.parameters()))
            with torch.inference_mode():
                torch.testing.assert_close(net(*inputs, hidden), original, rtol=0, atol=0)
        with self.assertRaisesRegex(ValueError, 'version two'):
            Policy(dict(SPEC, version=1), width=16, action_attention=True)

    def test_each_head_reads_only_its_own_slots_and_handles_empty_sets(self):
        head = ActionAttention(16)
        # Separate the two reads so each output's gradients show the exact
        # pieces it can see. Slot 0 is padding, 22 is the previous action.
        with torch.no_grad():
            head.out.weight[0, :32] = 1
            head.out.weight[1, 32:] = 1
        board = torch.zeros(3, 28, 32, dtype=torch.int32)
        board[:2, :, 1] = torch.arange(28)
        # Extra hosted rows, respectively installed and held. Zone 17
        # itself keeps compact's unknown status. Last slot is suppressed.
        board[:2, 25:, 1] = torch.tensor([17, 17, 13])
        board[:2, 25:27, 26] = torch.tensor([1, -1])
        board[:2, 27, 19] = 3
        side = torch.tensor([[0], [1], [0]])
        legal = torch.tensor([[True, True, False]] * 3)
        pieces = torch.randn(3, 28, 16, requires_grad=True)
        moves = torch.randn(3, 3, 16)
        delta = head(moves, pieces, board, side, legal)
        self.assertTrue(torch.isfinite(delta).all())
        self.assertFalse(delta[2].any())  # empty observation
        self.assertFalse(delta[:, 2].any())  # padded actions
        self.assertFalse(torch.equal(delta[0, 0], delta[0, 1]))
        for i in (0, 1):
            grad, = torch.autograd.grad(delta[:, :, i].sum(), pieces, retain_graph=True)
            reads = grad.abs().sum(-1) > 0
            for seat_id in (0, 1):
                self.assertEqual(reads[seat_id].nonzero().flatten().tolist(),
                                 [1, 2] if i == 0 else [3, 4, 5 + seat_id, 13, 14, 15, 16, 17, 25])
            self.assertFalse(reads[2].any())

    def test_policy_loss_opens_the_new_path_and_two_optimizer_groups_resume(self):
        net = Policy(COMPACT, width=16, depth=2)
        trunk = list(net.parameters())
        opt = optimizer(net)
        self.assertEqual([g['lr'] for g in opt.param_groups], [3e-6, 3e-4])
        groups = [list(map(id, g['params'])) for g in opt.param_groups]
        self.assertEqual(groups, [list(map(id, trunk)), list(map(id, net.action_attention.parameters()))])
        self.assertCountEqual(groups[0] + groups[1], map(id, net.parameters()))
        self.assertTrue(set(groups[0]).isdisjoint(groups[1]))
        x = batch_rows([seat(side).rows[1] for side in (0, 1)], 'cpu', COMPACT)
        hidden = torch.randn(2, 16)
        for step in range(2):
            opt.zero_grad(set_to_none=True)
            logits = net(*x, hidden)[0]
            torch.nn.functional.cross_entropy(logits, torch.tensor([0, 2])).backward()
            head = net.action_attention
            self.assertGreater(head.out.weight.grad.abs().sum(), 0)
            for grad in (head.query.weight.grad, *head.kv.weight.grad.chunk(2)):
                self.assertTrue(torch.isfinite(grad).all())
                self.assertEqual(bool(grad.any()), step > 0)
            opt.step()
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / 'policy.pt'
            save(path, net, opt, 2)
            loaded, snapshot = load(path, COMPACT, 'cpu')
            self.assertTrue(snapshot['config']['action_attention'])
            resumed = optimizer(loaded)
            resumed.load_state_dict(snapshot['optimizer'])
            torch.testing.assert_close(opt.state_dict(), resumed.state_dict(), rtol=0, atol=0)
            torch.testing.assert_close(loaded(*x, hidden), net(*x, hidden), rtol=0, atol=0)

    def test_learned_read_excludes_current_action_labels_and_matches_packed_readout(self):
        net = Policy(SPEC, width=16, depth=2, mechanics=True, action_attention=True)
        torch.nn.init.normal_(net.action_attention.out.weight, std=.1)
        row = seat(1).rows[0]
        changed = row.copy()
        changed[2:4], changed[-4:] = [1, -1], 1
        x = batch_rows([row, changed], 'cpu', SPEC)
        y = net(*x, torch.zeros(2, 16), selected=torch.tensor([0, 1]), return_chosen=True)
        for prediction in y[:4]:
            torch.testing.assert_close(prediction[0], prediction[1])
        self.assertFalse(torch.equal(y[-1][0], y[-1][1]))

        seqs, blocks = rollout()
        cache = Resident(seqs, SPEC, 3, 'cpu', pack_readout=True)
        x, hidden, _, answer, *_ = cache.gather(blocks, 3, True)
        layout = cache.readout_layout(blocks, x[2].size(1))

        def run(packing):
            out = net(*x, hidden, selected=answer, return_chosen=True, readout_layout=packing)
            loss = torch.nn.functional.cross_entropy(out[0], answer) + out[-1].square().mean()
            return out, torch.autograd.grad(loss, net.action_attention.parameters())

        dense = run(None)
        packed = run(layout)
        self.assertTrue(torch.equal(packed[0][0].isneginf(), x[2][:, :, 1] == 0))
        torch.testing.assert_close(dense, packed, atol=2e-6, rtol=1e-5)


if __name__ == '__main__':
    unittest.main()
