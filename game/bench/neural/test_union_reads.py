"""Cross-step projection sharing must preserve visibility, multiplicity and gradients."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Block
from union_reads import grouped


class ReadTests(unittest.TestCase):
    def test_first_observation_sees_no_future_rows_and_two_reads_share_gradients(self):
        torch.manual_seed(604)
        net = SimpleNamespace(training=True, spec={'profile': 'manual-compact-9-pass'},
                              config=dict(width=192, depth=3, mechanics=True), width=192,
                              _board_reads=(0, 2), _pack_moves=False, queries=range(8),
                              blocks=nn.ModuleList([Block(192), nn.Identity(), Block(192)]).double())
        # Duplicate A in the first window. C becomes visible only later.
        # Reversing A and B at the next step keeps both physical A copies.
        keys = torch.tensor([[0, 0, 1], [1, 0, 0], [0, 2, 2], [2, 0, 1]] * 4)
        valid = torch.ones_like(keys, dtype=torch.bool)
        valid[3::4, 2] = False
        slots = torch.tensor([0, 1, 2, 7, 8])
        index = torch.cat([slots, slots+24])
        mask = torch.tensor([[1, 1, 1, 0, 0], [1, 1, 1, 0, 0],
                             [1, 0, 0, 1, 1], [1, 0, 0, 1, 0]], dtype=torch.bool).repeat(2, 2, 1)
        x = torch.randn(16, 8, 192, dtype=torch.double, requires_grad=True)
        vectors = torch.randn(3, 192, dtype=torch.double, requires_grad=True)

        def run():
            source = vectors[keys]
            result = x
            for i in net._board_reads:
                result = net.blocks[i](result, source, valid)
            return result

        params = (x, vectors, *net.blocks.parameters())
        dense = run()
        expected = torch.autograd.grad(dense.square().sum(), params)
        with grouped(net, (index, mask, 3)):
            result = run()
        unseen = torch.autograd.grad(result[:2].sum(), vectors, retain_graph=True)[0][2]
        self.assertEqual(float(unseen.abs().max()), 0.)
        torch.testing.assert_close(dense, result, rtol=1e-10, atol=1e-10)
        for a, b in zip(expected, torch.autograd.grad(result.square().sum(), params), strict=True):
            torch.testing.assert_close(a, b, rtol=1e-10, atol=1e-10)


if __name__ == '__main__':
    unittest.main()
