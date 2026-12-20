"""Check the two bilinear maps, masking and head order of the narrowed policy."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Block
from narrow_reads import Read, factors


class NarrowTests(unittest.TestCase):
    def test_diagonal_product_prefers_directions_used_by_both_sides(self):
        left = torch.diag(torch.tensor([1., 50., .5], dtype=torch.double))
        right = torch.diag(torch.tensor([6., .001, 3.], dtype=torch.double))
        a, b, ratio = factors(left, right, 1)
        torch.testing.assert_close(a @ b.T, torch.diag(torch.tensor([1., 0., 0.], dtype=torch.double)))
        self.assertAlmostEqual(ratio, 6 / 7.55)

    @torch.inference_mode()
    def test_masked_softmax_scaling_value_bias_and_heads(self):
        torch.manual_seed(42)
        block = Block(32).eval()
        x = torch.randn(8, 8, 32)
        valid = torch.arange(11)[None] < torch.arange(3, 11)[:, None]
        source = torch.randn(8, 11, 32)
        # Just two varying coordinates per head. Nonzero constants in the
        # discarded coordinates must still reach the output through its bias.
        weight = block.kv.weight.view(2, 8, 4, 32)
        weight[:, :, 2:].zero_()
        block.kv.bias.view(2, 8, 4)[:, :, 2:] += 4
        fit, padded = Read(block), Read(block)
        for read, data in [(fit, source), (padded, source.masked_fill(~valid[..., None], 1e4))]:
            with block.register_forward_pre_hook(read.before), block.out.register_forward_pre_hook(read.pooled):
                expected = block(x, data, valid)
        self.assertEqual(fit.live, int(valid.sum()))
        torch.testing.assert_close(fit.key, padded.key)
        for width in (2, 4):
            small = deepcopy(block)
            energy = fit.narrow(small, width)
            self.assertEqual(small.kv.out_features, 16 * width)
            self.assertAlmostEqual(energy['values'], 1., places=6)
            torch.testing.assert_close(small(x, source, valid), expected, rtol=1e-5, atol=3e-6)


if __name__ == '__main__':
    unittest.main()
