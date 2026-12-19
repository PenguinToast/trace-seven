"""Tests for latent merging and comparisons over variable-length legal menus."""
import math
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from merge_queries import errors, merge


class QueryTests(unittest.TestCase):
    def test_balanced_matching_handles_nearest_neighbors_that_straddle_two_pairs(self):
        # Greedily taking the closest (3, 4) would force the long (0, 7) edge.
        queries = np.array([0., 7., 3., 4., 24., 20., 27., 23.])[:, None]
        groups, centers = merge(queries, 4)
        self.assertEqual(groups, [(0, 2), (1, 3), (4, 6), (5, 7)])
        np.testing.assert_equal(centers.ravel(), [1.5, 5.5, 25.5, 21.5])
        for size in (1, 2, 4, 8):
            groups, centers = merge(queries, size)
            self.assertEqual(sorted(i for group in groups for i in group), list(range(8)))
            self.assertEqual({len(g) for g in groups}, {8//size})
            np.testing.assert_equal(queries.mean(0), centers.mean(0))

    def test_legal_support_and_kl_direction(self):
        parent = np.array([[math.log(3), 0.], [5., -np.inf]])
        candidate = np.array([[0., 0.], [-20., -np.inf]])
        y = np.array([.2, -.1])
        v = np.array([.3, .4])
        changes = errors((parent, y), (candidate, v), [2, 1])
        np.testing.assert_allclose(changes, [[.75*math.log(1.5) + .25*math.log(.5), .25, 0., .01],
                                             [0., 0., 0., .25]])
        candidate[0] = [-1., 2.]
        self.assertEqual(errors((parent, y), (candidate, v), [2, 1])[0, 2], 1.)
        candidate[1, 1] = 0.
        with self.assertRaises(ValueError):
            errors((parent, y), (candidate, v), [2, 1])


if __name__ == '__main__':
    unittest.main()
