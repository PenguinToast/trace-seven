"""Guard the out-of-sample definition and unit of analysis for E1018."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from credit_deficits import contrasts, scores


class Deficits(unittest.TestCase):
    def test_partition_uses_prior_transfer_only(self):
        raw = np.zeros((4, 3, 5, 2, 4), dtype=int)
        raw[:, 0, :2, 1, 1] = 1
        raw[:, 0, 2:, 1, 0] = 1
        raw[:, 1:, :2, 0] = 1
        raw[:, 1:, 2:, 1] = 1
        self.assertEqual(scores(raw)[0].tolist(), [True, True, False, False, False])
        raw[0, 2, 0, 1, 2] = 1
        with self.assertRaises(ValueError):
            scores(raw)

    def test_joint_resampling_and_controls(self):
        raw = np.zeros((4, 3, 4, 2, 4), dtype=int)
        raw[:, 0, :2, 1, 1] = 1
        raw[:, 1:, :, 1, 1:] = 1
        raw[:, 2, 0, 0, 1:] = 1
        raw[0, 2, 1, 0, 1] = 1
        raw[:, 2, :, 0, 0] = 1
        draw = dict(behind=np.array([[0, 0], [1, 1]]), rest=np.array([[1, 0], [1, 0]]))
        result = contrasts(*scores(raw), [1,2,3], draw)
        group = result['behind']
        self.assertEqual(group['control'], [12, 12])
        self.assertEqual(group['wins'], [0, 13])
        self.assertEqual(group['games'], 24)
        self.assertAlmostEqual(group['change_pp'], 1300/24)
        self.assertEqual(group['change_by_grid'], [58.3333, 50.])
        np.testing.assert_allclose(result['change_pp'][1:], np.quantile([100/12,100], [.025,.975]))
        self.assertEqual(result['rest']['change_pp'], 0.)


if __name__ == '__main__':
    unittest.main()
