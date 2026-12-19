"""CPU checks for separate gradient edges through a shared BF16 source."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import join_cast as join


def paths(read, x, y, prior):
    with torch.autocast('cpu', dtype=torch.bfloat16):
        prev, first, second = read(x, y, prior)
        # Mimic the two independent Linear autocast operations.
        return prev, first.bfloat16(), second.bfloat16()


class JoinCast(unittest.TestCase):
    def test_missing_first_last_and_noncontiguous(self):
        generator = torch.Generator().manual_seed(332)
        for n, b, a in ((3, 1, 1), (5, 13, 6), (4, 185, 251)):
            x, y = (torch.randn(n, slots + 2, 192, generator=generator, requires_grad=True)[:, 1:-1]
                    for slots in (b, a))
            prior = torch.zeros(n, b * 2, dtype=torch.bool)[:, ::2]
            prior[1::3, 0] = True
            prior[2::3, -1] = True
            expected = paths(join.dense, x, y, prior)
            actual = paths(join.joined, x, y, prior)
            self.assertEqual(actual[1].data_ptr(), actual[2].data_ptr())
            self.assertIsNot(actual[1], actual[2])
            grads = tuple(torch.randn(*t.shape, 2, generator=generator, dtype=t.dtype)[..., 1]
                          for t in expected)
            saved = tuple(g.clone() for g in grads)
            want = torch.autograd.grad(expected, (x, y), grads)
            got = torch.autograd.grad(actual, (x, y), grads)
            for first, second in zip(expected + want + saved, actual + got + grads, strict=True):
                torch.testing.assert_close(first, second, rtol=0, atol=0)

    def test_widen_each_derivative_then_add_the_prior(self):
        x = torch.ones(1, 1, 192, requires_grad=True)
        y = torch.ones_like(x, requires_grad=True)
        prior = torch.ones(1, 1, dtype=torch.bool)
        # Summing the two BF16 edges before widening loses 1 at 256.
        # Summing the prior before the other derivative loses 1 at 2**32.
        for read in (join.dense, join.joined):
            outputs = paths(read, x, y, prior)
            prev, left, right = (torch.zeros_like(o) for o in outputs)
            left[:, :, 0], right[:, :, 0] = 256, 1
            left[:, :, 1], right[:, :, 1], prev[:, :, 1] = 2.**32, -(2.**32), 1
            dx, dy = torch.autograd.grad(outputs, (x, y), (prev, left, right))
            self.assertEqual(dx[0, 0, :2].tolist(), [257., 1.])
            self.assertEqual(dy[0, 0, :2].tolist(), [257., 0.])

    def test_reject_second_prior_even_if_address_fits_joined_buffer(self):
        x, y = torch.ones(3, 3, 192), torch.ones(3, 10, 192)
        prior = torch.zeros(3, 3, dtype=torch.bool)
        prior[1, :2] = True
        with self.assertRaises((RuntimeError, IndexError)):
            paths(join.joined, x, y, prior)
        with self.assertRaises(ValueError):
            paths(join.joined, x, y, prior.int())

    def test_fp32_and_oversized_paths_stay_dense(self):
        for amp, b, a, w in ((False, 2, 1, 192), (True, 257, 1, 192),
                              (True, 3, 257, 192), (True, 5, 3, 256)):
            x = torch.ones(1, b, w, requires_grad=True)
            y = torch.zeros(1, a, w, requires_grad=True)
            prior = torch.ones(1, b, dtype=torch.bool)
            with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                ref = join.dense(x, y, prior)
                out = join.joined(x, y, prior)
            self.assertIs(out[1], out[2])
            self.assertEqual(out[1].dtype, torch.float32)
            for first, second in zip(ref, out, strict=True):
                torch.testing.assert_close(first, second, rtol=0, atol=0)


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
