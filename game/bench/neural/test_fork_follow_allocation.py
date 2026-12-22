"""Match the number of continuations within policy, including resampled ties."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from fork_follow_allocation import learner, metrics


class FollowAllocation(unittest.TestCase):
    def test_use_only_opening_probabilities_and_rerank_on_each_draw(self):
        p = np.array([.25,.5,0.,.75])
        gain = np.array([10.,4.,0.,20.])
        counts = np.array([[1,1,1,1],[2,0,0,2],[0,3,0,1]])
        rows = learner(p,gain,counts)
        # First select the closest split. In the second draw both
        # tied copies of index zero precede the larger realized saving.
        np.testing.assert_allclose(rows,[[3,1,34,4,34/3],[4,2,60,20,30],[4,2,32,8,16]])
        np.testing.assert_array_equal(rows,learner(np.where(p>0,1-p,0),gain,counts))
        doubled = metrics(rows+rows)
        self.assertEqual(doubled['selected'],2)
        self.assertAlmostEqual(doubled['random_pct'],100/3)
        self.assertLess(doubled['lift_pp'],0)
        gain[2] = 1.
        with self.assertRaisesRegex(ValueError,'Invalid pairing'):
            learner(p,gain,counts)
