"""Algebra, optimizer ownership and scope of the pooled board-read experiment."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy
from pooled_attention import pooled_attention
from test_belief_loss import SPEC
from test_index import examples


class PooledAttentionTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        torch.manual_seed(141)

    def test_fp64_representative_shapes_all_gradients_and_masks(self):
        net = Policy(SPEC, width=192, depth=3).double()
        block = net.blocks[2]
        x = torch.randn(3, 8, 192, dtype=torch.float64, requires_grad=True)
        source = torch.randn(3, 120, 192, dtype=torch.float64, requires_grad=True)
        weights = torch.randn_like(x)
        masks = torch.rand(3, 120) > .35
        masks[1] = False
        masks[1, 77] = True
        masks[2] = False

        def evaluate(valid):
            y = block(x, source, valid)
            grads = torch.autograd.grad(y, (x, source, *block.parameters()), weights)
            return y.detach(), grads

        for valid in (None, masks):
            reference = evaluate(valid)
            with pooled_attention(net) as stats:
                actual = evaluate(valid)
            torch.testing.assert_close(actual, reference, atol=1e-11, rtol=1e-11)
            if valid is not None:
                self.assertEqual(actual[1][1][~valid].abs().sum().item(), 0)
            self.assertEqual(stats, dict(calls=1, observations=3, source_rows=360,
                                         dense_macs=3*9_216_000, pooled_macs=3*3_538_944))

    def test_training_copy_uses_its_own_weights_and_shared_counters(self):
        net = Policy(SPEC, width=32, depth=3, mechanics=True)
        original = list(net.parameters())
        optimizer = torch.optim.AdamW(net.parameters(), lr=.01)
        inputs, selected = examples()
        hidden = torch.zeros(2, 32)
        with pooled_attention(net) as stats:
            self.assertEqual(original, list(net.parameters()))
            for b in (net.readout, net.blocks[1]):
                self.assertNotIn('forward', vars(b))
            child, opt = deepcopy((net, optimizer))
            self.assertEqual(list(child.parameters()), opt.param_groups[0]['params'])
            before = child.blocks[0].kv.weight.detach().clone()
            outputs = child(*inputs, hidden, selected=selected, compute_belief=False)
            policy, values, _, memory, effects = outputs
            loss = policy[torch.arange(4), selected].sum() + values.sum() + memory.sum() + effects.sum()
            loss.backward()
            opt.step()
            self.assertTrue(all(p.grad is None for p in net.parameters()))
            self.assertTrue(torch.equal(before, net.blocks[0].kv.weight))
            self.assertFalse(torch.equal(before, child.blocks[0].kv.weight))
            self.assertEqual((stats['calls'], stats['observations'], stats['source_rows']), (2, 8, 88))
            for i in (0, 2):
                self.assertTrue(torch.isfinite(child.blocks[i].kv.bias.grad).all())
                self.assertIn(child.blocks[i].kv.bias, opt.state)
        # Even a copy that outlives the context uses the original calculation.
        child(*inputs, hidden)
        self.assertEqual(stats['calls'], 2)
        self.assertEqual(original, list(net.parameters()))
        for b in net.blocks:
            self.assertNotIn('forward', vars(b))

    def test_eval_and_training_probes_untouched_bfloat16_update_finite(self):
        net = Policy(SPEC, width=32, depth=3)
        inputs, _ = examples()
        hidden = torch.zeros(2, 32)
        ref = net.eval()(*inputs, hidden)
        with pooled_attention(net) as stats:
            torch.testing.assert_close(net(*inputs, hidden), ref, rtol=0, atol=0)
            with torch.no_grad():
                torch.testing.assert_close(net.train()(*inputs, hidden), ref, rtol=0, atol=0)
            self.assertEqual(stats['calls'], 0)
            with torch.autocast('cpu', dtype=torch.bfloat16):
                _, value, *_ = net(*inputs, hidden)
            value.sum().backward()
            self.assertEqual(stats['calls'], 2)
            for i in (0, 2):
                self.assertTrue(torch.isfinite(net.blocks[i].kv.weight.grad).all())

    def test_incompatible_and_nested_patches_fail_closed_and_restore(self):
        for options in (dict(depth=2), dict(depth=3, latent_tokens=16)):
            with self.assertRaises(ValueError), pooled_attention(Policy(SPEC, width=16, **options)):
                self.fail()
        net = Policy(SPEC, width=16, depth=3)
        x = torch.zeros(2, 8, 16)
        with self.assertRaisesRegex(ValueError, 'dense'), pooled_attention(net):
            with self.assertRaises(ValueError), pooled_attention(net):
                self.fail()
            net.blocks[0](x, x, registered=x)
        self.assertNotIn('forward', vars(net.blocks[0]))
        self.assertNotIn('forward', vars(net.blocks[2]))


if __name__ == '__main__':
    unittest.main()
