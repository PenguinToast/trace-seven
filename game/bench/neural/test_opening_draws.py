"""E957. Known half-draw effects with balanced bands."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from opening_draws import estimate, report


class Draws(unittest.TestCase):
    def test_opposite_preferences_recover_the_two_sampling_interventions(self):
        rows = np.tile([1., 0., .8, .4, .7, .2], (4, 5, 8, 1))
        u = np.broadcast_to([.125, .375, .625, .875]*2, rows.shape[:-1])
        # A win exactly when keeping. Half the hands favor keeping,
        # half favor replacing. P(keep) = .75 and .25 respectively.
        rows[:, :, 4:, 4:6] = [.3, .8]
        keep = u < np.asarray([.75]*4+[.25]*4)
        rows[..., 1] = keep
        result = estimate(rows, u, keep)
        self.assertAlmostEqual(result['keep_bias']['mean'], .25)
        self.assertAlmostEqual(result['favor']['mean'], 0.)
        self.assertAlmostEqual(result['favor_over_foil']['mean'], 0.)
        rows[:, :, 4:, 1] = ~keep[:, :, 4:]
        result = estimate(rows, u, keep)
        self.assertAlmostEqual(result['favor']['mean'], .25)
        self.assertAlmostEqual(result['favor_over_foil']['mean'], .5)
        # Matching only the wrong action half must give the opposite effect.
        rows[..., 4:6] = rows[..., 4:6][..., ::-1].copy()
        self.assertAlmostEqual(estimate(rows, u, keep)['favor']['mean'], -.25)

    def test_reject_wrong_draw_assignment_even_with_valid_totals(self):
        rows = np.tile([1., 0., .5, .5, .5, .8], (4, 5, 2, 2, 1))
        u = np.broadcast_to([.25, .75], rows.shape[:-1])
        with self.assertRaisesRegex(ValueError, 'reconstruct'):
            report(rows, u, u > .5)


if __name__ == '__main__':
    unittest.main()
