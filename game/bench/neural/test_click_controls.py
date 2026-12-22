"""Check that auxiliary labels influence only the intended gradients."""
import copy
import unittest

import numpy as np
import torch

from click_overlay import OrderForecast, centered
from click_screen import forecast, incremental, split


class ClickControlTest(unittest.TestCase):
    def test_mean_changes_no_logit_gradients_and_padding_is_inert(self):
        x = torch.tensor([[[0., 4.], [2., 0.], [9., 9.]], [[1., 1.]]*3], requires_grad=True)
        logits = torch.tensor([[0., 0., 5.], [2., 2., 2.]], requires_grad=True)
        mask = torch.tensor([[True, True, False], [False, False, False]])
        feature = centered(x, torch.tensor([1, 0]), logits, mask)
        self.assertTrue(torch.isfinite(feature).all())
        torch.testing.assert_close(feature[0], torch.tensor([1., -2.]))
        feature[0].sum().backward()
        self.assertIsNone(logits.grad)
        torch.testing.assert_close(x.grad[0], torch.tensor([[-.5, -.5], [.5, .5], [0., 0.]]))
        self.assertFalse(x.grad[1].any())

    def test_restored_order_probe_cannot_reuse_menu_weights(self):
        h = OrderForecast(3, 'probe', 'cpu')
        x = torch.ones(4, 3, requires_grad=True)
        y = torch.ones(4, 128)
        eligible = torch.tensor([True, False, True, False])
        for _ in range(2):
            h.objective(x, y, eligible)[0].backward()
            h.step()
        self.assertIsNone(x.grad)
        state = h.snapshot(0)
        restored = OrderForecast(3, 'probe', 'cpu', start=1, saved=state)
        for obj in (h, restored):
            obj.objective(x, y, eligible)[0].backward()
            obj.step()
        self.assertTrue(torch.equal(h.weight, restored.weight))
        for key in ('target', 'mode'):
            bad = copy.deepcopy(state)
            del bad[key]
            with self.assertRaises(ValueError):
                OrderForecast(3, 'probe', 'cpu', start=1, saved=bad)

    def test_no_extra_gain_if_the_action_is_identical_to_the_mean(self):
        rng = np.random.default_rng(1272)
        x = rng.standard_normal((21, 6))
        y = rng.standard_normal((14, 8))
        train, held, perm = np.arange(14), np.arange(14, 21), rng.permutation(14)
        a, b = forecast(x, train, held, y, perm)
        # A genuinely constant action contrast should add nothing.
        p, q = incremental(x, np.zeros_like(x), train, held, y, perm)
        np.testing.assert_allclose(p, a)
        np.testing.assert_allclose(q, b)

    def test_different_games_cannot_center_across_fit_and_check(self):
        events = np.array([[i, i//3, 1, kind] for i,kind in enumerate(
            (1, 2, 3, 1, 3, 2, 1, 3, 2, 1, 3, 2))], dtype=np.int64)
        roots = np.array([0, 3, 6, 9])
        train, fit, _, _ = split(events, roots, False, np.random.default_rng(0))
        test, check, _, _ = split(events, roots, True, np.random.default_rng(0))
        np.testing.assert_array_equal(train, [1, 2])
        np.testing.assert_array_equal(test, [0, 3])
        self.assertFalse(fit.any())
        self.assertTrue(check.any())
        np.testing.assert_array_equal(check[0], -check[1])


if __name__ == '__main__':
    unittest.main()
