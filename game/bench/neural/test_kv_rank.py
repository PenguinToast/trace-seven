"""Audit compression against masked examples and the full linear map."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kv_rank import Moments


class ProjectionTests(unittest.TestCase):
    @torch.inference_mode()
    def test_only_live_inputs_set_the_subspace_and_bias(self):
        # The third coordinate has a large mean but no variation. Padding
        # would make the second coordinate dominate if the mask were lost.
        x = torch.tensor([[[1., 2., 90.], [0., 1e6, -9.], [3., 2., 90.]],
                          [[5., 2., 90.], [7., 2., 90.], [0., 1e6, -9.]]])
        valid = x[:, :, 1] == 2
        layer = torch.nn.Linear(3, 6)
        layer.weight.copy_(torch.arange(18).reshape(6, 3))
        fit = Moments(3)
        for batch, mask in zip(x.split(1), valid.split(1), strict=True):
            fit.observe(None, (None, batch, mask))
        small, ratio = fit.compress(layer, 1)
        self.assertEqual(fit.count, 4)
        self.assertAlmostEqual(ratio, 1.)
        torch.testing.assert_close(small(x[valid]), layer(x[valid]))

    @torch.inference_mode()
    def test_retained_variance_predicts_residual_with_two_distinct_directions(self):
        x = torch.tensor([[[1., -2.], [3., -2.], [1., 0.], [3., 0.]]])
        layer = torch.nn.Linear(2, 4)
        layer.weight.copy_(torch.tensor([[1., 0.], [0., 3.], [0., 0.], [0., 0.]]))
        fit = Moments(2)
        fit.observe(None, (None, x, torch.ones(1, 4, dtype=torch.bool)))
        small, ratio = fit.compress(layer, 1)
        self.assertAlmostEqual(ratio, .9)
        y = layer(x)
        torch.testing.assert_close(y.mean(1), small(x).mean(1))
        self.assertAlmostEqual(float((y-small(x)).square().sum()/(y-y.mean(1)).square().sum()), .1)


if __name__ == '__main__':
    unittest.main()
