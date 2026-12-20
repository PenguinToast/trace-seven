"""CPU gradient invariants at the E785 policy/value branch point."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from context_route import split


class ContextRoute(unittest.TestCase):
    def test_only_opposed_voluntary_gradients_are_projected(self):
        legal = torch.tensor([[1, 1], [1, 1], [1, 1], [1, 1], [1, 0], [0, 0]], dtype=torch.bool)
        for dtype in (torch.float32, torch.bfloat16):
            a = torch.tensor([[2, 1], [0, 0], [2, 1], [2, 1], [2, 1], [2, 1]], dtype=dtype)
            b = torch.tensor([[-1, -3], [2, -1], [1, -2], [2, 4], [-1, -3], [-1, -3]], dtype=dtype)
            x = torch.ones_like(a, requires_grad=True)
            readout, value = split(x, legal, True)
            self.assertTrue(torch.equal(readout, x) and torch.equal(value, x))
            routed, = torch.autograd.grad((readout, value), x, (a, b))
            # Remove -[2,1] from the first critic gradient. No-op on zero,
            # orthogonal, aligned, singleton and padded rows respectively.
            self.assertEqual(routed[0].tolist(), [3., -1.])
            self.assertTrue(torch.equal(routed[1:], (a+b)[1:]))
            self.assertEqual(routed.dtype, dtype)
            self.assertEqual(float((routed[0]-a[0]) @ a[0]), 0.)

    def test_head_gradients_and_forward_are_identical_before_global_clip(self):
        legal = torch.tensor([[True, True], [True, False]])

        def backward(enabled):
            x = torch.tensor([[1., 2.], [3., 4.]], requires_grad=True)
            heads = [torch.tensor(v, requires_grad=True) for v in ([2., 0.], [0., 1.], [-1., -3.])]
            readout, value = split(x, legal, enabled)
            if not enabled:
                self.assertIs(readout, x)
                self.assertIs(value, x)
            logits = readout @ heads[0], readout @ heads[1], value @ heads[2]
            return logits, torch.autograd.grad(sum(logits).sum(), (x, *heads))

        original, (base, *before) = backward(False)
        actual, (routed, *after) = backward(True)
        for a, b in zip((*original, *before), (*actual, *after), strict=True):
            self.assertTrue(torch.equal(a, b))
        self.assertEqual(base.tolist(), [[1., -2.], [1., -2.]])
        self.assertEqual(routed.tolist(), [[3., -1.], [1., -2.]])

    def test_bad_menu_or_arm_fails_before_backward(self):
        x = torch.ones(2, 4)
        legal = torch.ones(2, 3, dtype=torch.bool)
        for menu, flag in ((legal[0], True), (legal[:1], True), (legal.float(), True), (legal, 1)):
            with self.assertRaises(ValueError):
                split(x, menu, flag)


if __name__ == '__main__':
    unittest.main()
