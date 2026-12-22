"""Check conditional planning, tie order and independent forecast folds."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_margins as plans


class PlanMargins(unittest.TestCase):
    def test_same_budget_different_opening_and_horizon(self):
        # B has the higher mean, A has the single best continuation.
        early = np.repeat([[1.], [-1.], [.25], [.5]], 4, axis=1)
        late = np.zeros_like(early)
        p, _, _, _ = plans.select(np.stack([early, late]))
        np.testing.assert_array_equal(p[0], [[.5, .5, 0, 0], [0, 0, .5, .5],
                                             [0, 0, 0, 1], [1, 0, 0, 0]])
        np.testing.assert_array_equal(p[1, 2:], [[1, 0, 0, 0]]*2)
        fallback, *rest = plans.select(None)
        np.testing.assert_array_equal(fallback, np.tile(p[0, 0], (2, 4, 1)))
        self.assertFalse(any(x.any() for x in rest))

    def test_opposite_cell_cannot_change_fit_and_values_use_win_scale(self):
        # Only scenario 00 separates the selectors. The other three prefer
        # B0 for both selectors and value A0 increasingly poorly.
        table = np.array([[1., .5, 0., -1.], [-1., -1., -1., -1.],
                          [.5, 1., 1., 1.], [.5, 1., 1., 1.]])
        _, margins, contrast, changes = plans.select(np.stack([table, table]))
        np.testing.assert_array_equal(changes, [.25, .25])
        np.testing.assert_array_equal(contrast, [[.25, 0., -.25, 0.]]*2)
        # Signed differences divided by two, averaged over four cells.
        np.testing.assert_array_equal(margins, [[.0625, -.0625, -.125, -.25]]*2)


if __name__ == '__main__':
    unittest.main()
