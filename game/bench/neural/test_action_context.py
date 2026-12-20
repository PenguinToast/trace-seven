"""Dense, packed and shared PPO must implement the same policy and derivatives."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from encoder_pack import Layout, forward
from model import ActionContext, Policy
from resident import Resident
from test_encoder_pack import fixture, LIBRARY


class ActionContextTest(unittest.TestCase):
    def test_side_conditioning_matches_explicit_diagonal_and_excludes_other_seat(self):
        head = ActionContext(8, .7)
        with torch.no_grad():
            head.weight.copy_(torch.arange(16).view(2, 8)/16)
        readout = torch.randn(4, 5, 8)
        context = torch.randn(4, 8)
        sides = torch.tensor([[1], [0], [0], [1]])
        actual = head(readout, context, sides)
        expected = torch.einsum('nmw,nw,nw->nm', readout, context, head.weight[sides[:, 0]])*.7
        torch.testing.assert_close(actual, expected)
        actual[1:3].sum().backward()
        self.assertEqual(head.weight.grad[1].abs().sum(), 0.)
        self.assertGreater(head.weight.grad[0].abs().sum(), 0.)

    def test_no_change_at_birth_and_strict_roundtrip(self):
        net, seqs, blocks = fixture()
        cache = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        inputs, hidden, _, chosen, *_ = cache.gather(blocks, 16, False)
        old = net(*inputs, hidden, chosen)
        before = list(net.state_dict())
        rng = torch.get_rng_state()
        for bad in (0., -1., True, float('inf'), float('nan')):
            with self.assertRaises(ValueError):
                net.enable_interaction(bad)
        net.enable_interaction(1.)
        self.assertTrue(torch.equal(rng, torch.get_rng_state()))
        self.assertEqual(list(net.state_dict()), before+['interaction.weight'])
        fresh = net(*inputs, hidden, chosen)
        self.assertTrue(all(torch.equal(x, y) for x, y in zip(old, fresh, strict=True)))
        with torch.no_grad():
            net.interaction.weight.normal_(0., .01)
        clone = Policy(net.spec, **net.config)
        clone.load_state_dict(net.state_dict(), strict=True)
        with self.assertRaises(ValueError):
            clone.enable_interaction(.5)
        after = clone(*inputs, hidden, chosen)
        self.assertFalse(torch.equal(old[0], after[0]))
        self.assertTrue(torch.equal(old[0].isneginf(), after[0].isneginf()))
        self.assertTrue(all(torch.equal(x, y) for x, y in zip(old[1:], after[1:], strict=True)))

    @unittest.skipUnless(LIBRARY, 'Set TRACE7_UNION_LIBRARY to the E627 build')
    def test_nonzero_logits_gradients_and_causality_across_paths(self):
        net, seqs, blocks = fixture()
        net.enable_interaction(1.)
        with torch.no_grad():
            net.interaction.weight.normal_(0., .01)
        cache = Resident(seqs, net.spec, 16, 'cpu', beliefs=False)
        packed_cache = Resident(seqs, net.spec, 16, 'cpu', beliefs=False, pack_readout=True)
        inputs, hidden, _, chosen, *_ = cache.gather(blocks, 16, False)
        width = inputs[2].size(1)
        layout = packed_cache.readout_layout(blocks, width)
        data = Layout(cache, cache, LIBRARY).gather(blocks, width)
        args = (*inputs, hidden, chosen)
        dense = net(*args, compute_belief=False)[0]
        packed = net(*args, compute_belief=False, readout_layout=layout)[0]
        shared = forward(net, data, *args)[0]
        first = shared[-16:-8, 0].sum()
        grad, = torch.autograd.grad(first, net.design.weight, retain_graph=True)
        self.assertEqual(grad[4].abs().max(), 0.)

        def gradients(scores):
            loss = scores.log_softmax(1).gather(1, chosen[:, None]).mean()
            return torch.autograd.grad(loss, tuple(net.parameters()), allow_unused=True)
        expected = gradients(dense)
        self.assertGreater(expected[-1].abs().sum(), 0.)
        for logits in packed, shared:
            torch.testing.assert_close(logits, dense, rtol=2e-5, atol=3e-6)
            for actual, ref in zip(gradients(logits), expected, strict=True):
                torch.testing.assert_close(actual, ref, rtol=5e-4, atol=4e-6)


if __name__ == '__main__':
    unittest.main()
