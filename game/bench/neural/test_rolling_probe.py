"""E862. Check the frozen reference gradient and exact game sampling error."""
from itertools import combinations
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from reference_kl import divergence
from rolling_probe import derivative, measure


class RollingProbe(unittest.TestCase):
    def test_gradient_of_sampled_reference_including_forced_and_padded_rows(self):
        x = torch.randn(4, 3, 5, dtype=torch.double, generator=torch.Generator().manual_seed(862))
        valid = torch.arange(3)[None, :] < torch.tensor([2, 1, 3, 2])[:, None]
        active = valid.sum(1) > 1
        weights = torch.arange(5, dtype=torch.double).div(5).requires_grad_()
        logp = (x @ weights).masked_fill(~valid, -torch.inf).log_softmax(1)
        prior, behavior = [x[:, :, i].masked_fill(~valid, -torch.inf).log_softmax(1).masked_fill(~valid, 0.)
                           for i in (0, 1)]
        # Two complete games. Each draw gets one game with probability one half.
        estimates = []
        for selected in (torch.tensor([1, 1, 0, 0]), torch.tensor([0, 0, 1, 1])):
            fixed = behavior + 2*selected[:, None]*(prior-behavior)
            actual = derivative(logp, fixed, x, active)
            expected, = torch.autograd.grad(divergence(logp, fixed, active), weights, retain_graph=True)
            torch.testing.assert_close(actual.sum(0), expected)
            self.assertFalse(actual[1].any())
            estimates.append(actual)
        torch.testing.assert_close(sum(estimates)/2, derivative(logp, prior, x, active))

    def test_all_pairs_reproduce_finite_population_error(self):
        full = np.array([[2., 1.], [-1., 0.], [1., 2.], [1., -1.]])
        control = np.array([[1., 0.], [0., 0.], [0., 2.], [0., -1.]])
        subsets = np.array([[i in pair for i in range(4)] for pair in combinations(range(4), 2)])
        stats = measure(full, control, subsets)
        error = [2*(full[pair]-control[pair]).sum(0) - (full-control).sum(0) for pair in subsets]
        rms = np.sqrt(np.square(error).sum(1).mean()) / np.linalg.norm(full.sum(0))
        self.assertAlmostEqual(stats['relative_rms'], rms)
        self.assertEqual(measure(full, control, np.ones_like(subsets))['relative_rms'], 0.)
        with self.assertRaises(ValueError):
            measure(full, control, np.zeros_like(subsets))


if __name__ == '__main__':
    torch.set_num_threads(1)
    unittest.main()
