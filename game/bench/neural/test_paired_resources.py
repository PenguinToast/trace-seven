import unittest

import torch

import paired_resources as p


class PairedResources(unittest.TestCase):
    def test_remove_only_common_gradient(self):
        torch.manual_seed(4)
        errors = torch.randn(3, 2, 2, 2, 14, requires_grad=True)
        seen = torch.tensor([[[0, 0], [1, 0]], [[1, 0], [1, 1]], [[1, 1], [0, 0]]], dtype=torch.bool)
        middle, contrast = p.error_terms(errors, seen)
        direct = errors.square().mean((2, 4))[seen].mean()
        torch.testing.assert_close(middle+contrast, direct)
        torch.testing.assert_close(p.error_terms(errors+42, seen)[1], contrast)
        grad = torch.autograd.grad(contrast, errors)[0]
        self.assertTrue(grad.abs().sum() > 0)
        self.assertFalse(grad.sum(2).any())
        self.assertFalse(grad.transpose(2, 3)[~seen].any())
        empty = p.error_terms(errors, torch.zeros_like(seen))
        self.assertEqual(float(sum(empty).detach()), 0.)

    def test_missing_survivors_do_not_affect_scale_or_labels(self):
        torch.manual_seed(5)
        seen = torch.tensor([[[1, 0], [1, 1]]], dtype=torch.bool)
        current = torch.randn(2, 14)
        x = torch.randn(1, 2, 2, 2, 14)
        before = p.normalize(x, seen, current)
        x[0, 0, :, 1] = 500
        after = p.normalize(x, seen, current)
        torch.testing.assert_close(before, after)
        self.assertFalse(after[0][0, 0, :, 1].any())

    def test_order_does_not_favor_the_original_move(self):
        torch.manual_seed(6)
        net = p.Gap()
        actions = torch.randn(6, 2, 192+p.menu.WIDTH)
        actions[..., 192:] = 0.
        mean = torch.randn(6, 1, actions.size(-1))
        with torch.no_grad():
            net.resources.normal_()
            net.output.weight.normal_()
            score, resources = net.predict(actions, mean)
            reverse, other = net.predict(actions.flip(1), mean)
        self.assertTrue(score.abs().sum() > 0)
        torch.testing.assert_close(score, -reverse)
        torch.testing.assert_close(resources, other.flip(1))


if __name__ == '__main__':
    unittest.main()
