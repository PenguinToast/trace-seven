"""Measure agreement on probability changes even with unequal legal menus."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from span_agreement import score, summarize


class AgreementTest(unittest.TestCase):
    def test_opposite_directions_cancel_only_in_the_mixture(self):
        p = np.array([[[.5, .5], [1, 0]], [[.25, .75], [1, 0]], [[.75, .25], [1, 0]]])
        with np.errstate(divide='ignore'):
            logits = np.log(p)
        values = np.array([[0., 0.], [.5, 0], [1., 0]])
        x = score(logits, values, np.array([2, 1]), np.array([1., 0.]), 1.)
        np.testing.assert_allclose(x[0, :3], [.25, 0., .5], atol=1e-14)
        np.testing.assert_array_equal(x[1, :7], 0.)
        group = summarize(np.tile(np.r_[1, x[0]], (5, 1)))
        self.assertAlmostEqual(group['cosine'], -1.)
        self.assertAlmostEqual(group['parent_brier'], .25)
        self.assertAlmostEqual(group['midpoint_brier'], .03125)
        self.assertAlmostEqual(group['favorite_disagreement'], 1.)
        logits[2, 1, 1] = 0.
        with self.assertRaisesRegex(ValueError, 'mask'):
            score(logits, values, np.array([2, 1]), np.array([1., 0.]), 1.)


if __name__ == '__main__':
    unittest.main()
