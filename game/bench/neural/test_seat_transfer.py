"""Checks for the seat transfer estimator, with no archived data required."""
from pathlib import Path
import sys
import unittest
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from seat_transfer import allocate, mask, partition


class TransferTests(unittest.TestCase):
    def test_registration_components(self):
        def pair(c, r):
            return [dict(side=s, identity=s, cards={k: 3}) for s, k in zip(('corp', 'runner'), (c, r))]
        # Joining indirectly through either list must never cross a fold.
        split = partition([pair('a','x'), pair('b','y'), pair('b','x'),
                           pair('c','z'), pair('d','w'), pair('e','q')])
        self.assertEqual(split, [[0, 1, 2], [3, 4, 5]])

    def test_interaction_and_momentum(self):
        zero, corp, runner, both = (torch.tensor([k, 11.]) for k in (1., 3., 2., 5.))
        left, right = allocate(zero, corp, runner, both)
        self.assertTrue(torch.equal(left, torch.tensor([2.5, 0.])))
        self.assertTrue(torch.equal(right, torch.tensor([1.5, 0.])))
        self.assertTrue(torch.equal(left+right, both-zero))

    def test_gradient_mask_keeps_mixed_denominators(self):
        state = torch.tensor([[0], [1], [1]])
        def derivative(seat=None, outputs=(0, 1, 4)):
            p = torch.tensor(1., requires_grad=True)
            actor = p*torch.tensor([[1., 2.], [3., 4.], [5., 6.]])
            value = torch.stack([p, 2*p, 4*p])
            mechanics = p*torch.tensor([[4.], [6.], [8.]])
            if seat is not None:
                mask(seat, outputs)(None, (state,), (actor, value, None, None, mechanics))
            (actor.mean()+value.mean()+mechanics.mean()).backward()
            return p.grad
        torch.testing.assert_close(derivative(0)+derivative(1), derivative())
        torch.testing.assert_close(derivative(0, (0,)), torch.tensor(.5))
        torch.testing.assert_close(derivative(1, (1,)), torch.tensor(2.))


if __name__ == '__main__':
    unittest.main()
