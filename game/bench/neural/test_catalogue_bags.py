"""Exercise the real reduction and its device boundaries before timing any training."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalogue_bags as bags


DEVICE = 'cpu'


class CatalogueBags(unittest.TestCase):
    def setUp(self):
        self.before = torch.are_deterministic_algorithms_enabled()
        torch.use_deterministic_algorithms(True)
        self.gen = torch.Generator().manual_seed(482)

    def tearDown(self):
        torch.use_deterministic_algorithms(self.before)

    def check(self, ids, width, count, *, strided=False):
        table = torch.randn(count, width, generator=self.gen).to(DEVICE).requires_grad_()
        ids = ids.to(DEVICE)
        # Deliberately include nonzero derivatives for every dummy row.
        grad = torch.randn(*ids.shape, width*(2 if strided else 1), generator=self.gen).to(DEVICE)
        if strided:
            grad = grad[..., ::2]
        expected = table[ids]
        reference, = torch.autograd.grad(expected, table, grad)
        with torch.autocast(DEVICE, dtype=torch.bfloat16):
            actual = bags.lookup(table, ids)
        candidate, = torch.autograd.grad(actual, table, grad)
        self.assertEqual(candidate.dtype, torch.float32)
        self.assertTrue(torch.equal(expected, actual))
        torch.testing.assert_close(candidate, reference, atol=0, rtol=0)

    def test_order_including_empty_designs_hidden_cards_and_padding(self):
        ids = torch.tensor([[7, 0, 3, 7], [2, 3, 0, 3], [7, 0, 3, 0]]).t()
        permutation, offsets = bags.layout(ids.to(DEVICE), 9)
        self.assertEqual(permutation.dtype, torch.int32)
        self.assertEqual(offsets.dtype, torch.int32)
        self.assertEqual(offsets.tolist(), [0, 4, 4, 5, 9, 9, 9, 9, 12, 12])
        self.assertEqual(permutation.tolist(), sorted(range(ids.numel()), key=ids.flatten().tolist().__getitem__))
        self.check(ids, 7, 9, strided=True)

    def test_order_sensitive_cancellation_in_a_real_zero_row(self):
        bank = torch.zeros(742, 192, device=DEVICE, requires_grad=True)
        ids = torch.tensor([[0, 614, 0, 741, 0, 1, 0]], device=DEVICE)
        gradient = torch.tensor([2.**25, 1., 1., 2., -2.**25, -5., 3.], device=DEVICE)
        actual = bags.lookup(bank, ids)
        actual.backward(gradient[None, :, None].expand_as(actual))
        self.assertTrue((bank.grad[0] == 3).all())
        self.assertTrue((bank.grad[1] == -5).all())
        self.assertTrue((bank.grad[614] == 1).all())
        self.assertTrue((bank.grad[741] == 2).all())

    def test_hot_design_and_long_stride(self):
        # Match the measured slot scale including more than 18,788
        # concurrent real zero IDs. Deliberately leave many IDs unused.
        n = 175 if DEVICE == 'cuda' else 41
        ids = torch.randint(0, 400, (1024, n), generator=self.gen)
        ids[:, :19] = 0
        ids[:, -7:] = 614 + torch.arange(1024)[:, None] % 128
        self.check(ids, 192, 742)
        self.check(ids[:, ::3], 192, 742, strided=True)

    def test_address_limits_and_bounds(self):
        ids = torch.full((256, 1024), 8190, device=DEVICE, dtype=torch.long)
        ids[0, 0] = 0
        order, offsets = bags.layout(ids, 8191)
        self.assertTrue(torch.equal(order, torch.arange(bags.STRIDE, dtype=torch.int32, device=DEVICE)))
        self.assertEqual(offsets[-2:].tolist(), [1, bags.STRIDE])
        with self.assertRaises(ValueError):
            bags.layout(ids, 8192)
        with self.assertRaises(ValueError):
            bags.layout(torch.zeros(257, 1024, dtype=torch.long), 742)
        if DEVICE == 'cpu':
            for idx in [-1, 742]:
                with self.assertRaises((IndexError, RuntimeError)):
                    bags.lookup(torch.zeros(742, 4), torch.tensor([[idx]]))


if __name__ == '__main__':
    if sys.argv[1:] == ['--cuda']:
        DEVICE = 'cuda'
        sys.argv.pop()
    torch.set_num_threads(1)
    unittest.main()
