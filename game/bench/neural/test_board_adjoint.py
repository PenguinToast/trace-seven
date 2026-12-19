"""Exact CPU board reads and accumulation order for the E352 prototype."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import board_adjoint as joint
import menu_pointer as menu


class BoardAdjoint(unittest.TestCase):
    def test_noncontiguous_prior_menu_collisions_and_empty_rows(self):
        gen = torch.Generator().manual_seed(601)
        for amp in (False, True):
            for b, m, d in ((2, 1, 16), (11, 9, 32), (129, 49, 192)):
                with self.subTest(amp=amp, shape=(b, m, d)):
                    x = torch.randn(6, b, d, generator=gen, requires_grad=True)
                    pair = torch.randint(0, b+1, (6, m, 2), generator=gen)
                    pair[0] = 0
                    pair[1, :, :] = b
                    pair[2, :, 0] = 0
                    pair[3, :, 1] = 0
                    pair[4] = 0
                    prior = torch.zeros(6, b, dtype=torch.bool)
                    prior[1:5, -1] = True
                    first, second = pair.unbind(2)
                    suffix = torch.zeros(6, m, d)
                    with torch.autocast('cpu', dtype=torch.bfloat16, enabled=amp):
                        one, two = menu.pair(x, first, second)
                        previous = prior[:, None].float() @ x
                        dense = torch.cat((x, suffix), dim=1)
                        control = (one, two, previous, dense)
                        candidate = joint.joint(x, first, second, prior)
                        trial = (*candidate[:3], torch.cat((candidate[3], suffix), dim=1))
                    gradients = [torch.randn(6, d, y.size(1), generator=gen, dtype=y.dtype).transpose(1, 2)
                                 for y in control]
                    for a, b0 in zip(control, trial, strict=True):
                        torch.testing.assert_close(a, b0, rtol=0, atol=0)
                    expected, = torch.autograd.grad(control, x, gradients)
                    copy = gradients[-1].clone()
                    actual, = torch.autograd.grad(trial, x, gradients)
                    self.assertTrue(torch.equal(expected, actual))
                    self.assertTrue(torch.equal(copy, gradients[-1]))

    def test_add_prior_before_reducing_two_independent_channels(self):
        x = torch.ones(1, 1, 2, requires_grad=True)
        links = torch.ones(1, 2, dtype=torch.long)
        out = joint.joint(x, links, links, links[:, :1].bool())
        # Feature 0 gains 1 if the two channels are accumulated as one.
        # Feature 1 loses 2 if the menu is added before the prior.
        source = torch.tensor([[[1e20, 2.], [1., 0.]]])
        target = torch.tensor([[[-1e20, 0.], [1., 0.]]])
        previous = torch.tensor([[[0., -1e20]]])
        dense = torch.tensor([[[1., 1e20]]])
        grad, = torch.autograd.grad(out, x, [source, target, previous, dense])
        self.assertEqual(grad.tolist(), [[[1., 2.]]])
        self.assertEqual(dense[0, 0, 1], torch.tensor(1e20))

    def test_bad_local_pointers_and_duplicate_priors_rejected(self):
        pieces = torch.ones(2, 3, 4)
        links = torch.zeros(2, 1, dtype=torch.long)
        history = torch.zeros(2, 3, dtype=torch.bool)
        for invalid in (-1, 4):
            bad = torch.tensor([[invalid], [0]])
            for args in ((bad, links), (links, bad)):
                with self.assertRaises((IndexError, RuntimeError)):
                    joint.joint(pieces, *args, history)
        history[0, :2] = True
        with self.assertRaisesRegex(ValueError, 'Multiple'):
            joint.joint(pieces, links, links, history)
        with self.assertRaisesRegex(ValueError, 'E300'):
            joint.inject(b'another source')

    def test_empty_menu_and_absent_prior_are_identity_in_backward(self):
        x = torch.randn(4, 7, 11, requires_grad=True)
        links = torch.zeros(4, 3, dtype=torch.long)
        history = torch.zeros(4, 7, dtype=torch.bool)
        _, _, _, dense = joint.joint(x, links, links, history)
        derivative, = torch.autograd.grad(dense.sum(), x)
        self.assertTrue(torch.equal(derivative, torch.ones_like(x)))

    def test_real_slot_accounting_deduplicates_addresses_and_counts_prior_overlap(self):
        b, a = 5, 3
        row = torch.zeros(52+32*b+36*a+b, dtype=torch.int16)
        row[:2] = torch.tensor([b, a])
        row[53+32*2] = 22
        pointers = row[52+32*b:-b].view(a, 36)[:, 2:4]
        pointers[:] = torch.tensor([[3, 0], [3, 5], [5, 3]])
        self.assertEqual(joint._shape(row.numpy()), (b, a, 2, 1, 1))
        self.assertEqual(joint.traffic(b, 2, 1, width=1), dict(menu_bytes=148, joint_bytes=64))
        pointers[2, 1] = b+1
        with self.assertRaisesRegex(ValueError, 'physical'):
            joint._shape(row.numpy())
