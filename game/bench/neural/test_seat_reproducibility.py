"""Cross-lane agreement must compare complete histories under one geometry."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from seat_reproducibility import components, cosine, disagreement, metric_matrices, subsets
from step_fit import WIDTH


class ReproducibilityTest(unittest.TestCase):
    def test_budgets_ignore_test_counts_and_keep_aliases_together(self):
        ids = np.r_[np.arange(50), 0]
        counts = np.ones((2, len(ids), 2, 3), dtype=int)
        counts[:, :, 1] *= 2
        selected = subsets(ids, counts, 0)
        self.assertFalse(selected[:, ids % 5 != 0].any())
        np.testing.assert_array_equal(selected[:, :50].sum(1), 5)
        np.testing.assert_array_equal(selected[:, 0], selected[:, -1])
        counts[:, ids % 5 == 0, 1] *= 30
        np.testing.assert_array_equal(selected, subsets(ids, counts, 0))

    def test_gae_crosses_two_phases_before_attribution(self):
        rows = np.array([[0, 0, 2, 0, 1], [0, 1, 2, 1, -1], [0, 0, 2, 1, 1]])
        x = np.zeros((6, WIDTH))
        x[1::2, 0] = 2
        tape = (x, np.zeros(len(x)), rows, np.zeros(3), np.arange(1), 'pin')
        g, n, fisher = components(tape, np.array([0, 2, 1]))
        np.testing.assert_array_equal(n[0], [[1, 1, 0], [0, 0, 1]])
        np.testing.assert_allclose(g[0, :, :, 0], [[-.8, 1., 0.], [0., 0., -1.]])
        np.testing.assert_allclose(fisher[0, :, 0, 0], [2., 1.])

    def test_signed_phase_contributions_include_cross_terms(self):
        # A and B partially cancel. Attributing each term in isolation
        # would overstate disagreement and miss the negative contribution.
        parts = np.array([[[1., 0], [0., 1], [0., 0]],
                          [[1., 0], [0., -3], [0., 1]]])
        gap = disagreement(parts)
        self.assertLess(gap['other'], 0)
        self.assertAlmostEqual(sum(gap.values()), 1-cosine(*parts.sum(1)))

    def test_menu_and_damped_geometry_weight_axes_differently(self):
        raw, menu, damped = metric_matrices(np.diag([3., 1.]))
        g = np.array([[1., 1.], [1., -1.]])
        self.assertAlmostEqual(cosine(*(g @ raw)), 0.)
        self.assertAlmostEqual(cosine(*(g @ menu)), .5)
        self.assertAlmostEqual(cosine(*(g @ damped)), -.25)


if __name__ == '__main__':
    unittest.main()
