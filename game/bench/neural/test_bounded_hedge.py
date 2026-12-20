"""E784. The actor changes direction without changing the scalar clipped objective."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import hedge_ratio


class Hedge(unittest.TestCase):
    def test_masked_menu_gradient_and_clipped_rows(self):
        p = torch.tensor([[.98, .02, 0.], [1., 0., 0.], [.2, .3, .5], [.2, .3, .5]], dtype=torch.float64)
        logits = p.log().requires_grad_()
        logp = logits.log_softmax(1)
        answer = torch.tensor([1, 0, 2, 0])
        old = torch.tensor([.02, 1., .25, .4], dtype=p.dtype).log()
        ratio = (logp.gather(1, answer[:, None]).flatten()-old).exp()
        score = hedge_ratio(logits, logp, answer, ratio)
        self.assertTrue(torch.equal(ratio, score))
        advantage = torch.tensor([1., 1., 1., -1.])
        torch.minimum(score*advantage, score.clamp(.8, 1.2)*advantage).sum().backward()
        expected = torch.zeros_like(logits)
        expected[0, :2] = torch.tensor([-1., 1.], dtype=p.dtype) * (4*.5/.58)
        torch.testing.assert_close(logits.grad, expected)

    def test_expected_gradient_cancels_a_constant_baseline_under_changed_sampling(self):
        p = torch.tensor([.88, .09, .03], dtype=torch.float64)
        old = torch.tensor([.6, .21, .19], dtype=p.dtype)
        logits = p.log().requires_grad_()
        menu = logits.expand(3, -1)
        logp = menu.log_softmax(1)
        r = hedge_ratio(menu, logp, torch.arange(3), logp.diag().exp()/old)
        (r*old).sum().backward(retain_graph=True)
        torch.testing.assert_close(logits.grad, torch.zeros_like(logits))
        advantage = torch.tensor([-.1, .1, .4], dtype=p.dtype)
        q = torch.minimum(p*4, p.new_tensor(1./3))
        (r*old*advantage).sum().backward()
        torch.testing.assert_close(logits.grad, q*(advantage - (q*advantage).sum()/q.sum()))

    def test_balanced_menus_preserve_the_ordinary_gradient(self):
        logits = torch.zeros(4, 4, requires_grad=True)
        logp = logits.log_softmax(1)
        ratio = (logp.diagonal() + 1.2).exp()
        bounded = hedge_ratio(logits, logp, torch.arange(4), ratio)
        normal, = torch.autograd.grad(ratio.sum(), logits, retain_graph=True)
        actual, = torch.autograd.grad(bounded.sum(), logits)
        torch.testing.assert_close(actual, normal)


if __name__ == '__main__':
    unittest.main()
