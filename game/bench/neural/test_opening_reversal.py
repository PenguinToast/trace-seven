import sys
import unittest
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from opening_reversal import partition, preference


class ReversalTest(unittest.TestCase):
    def test_never_uses_classifying_suffix_to_score_a_reversal(self):
        # Only the first suffix reverses. The eventual winner in that
        # suffix agrees with the later forecast. The held draws disagree.
        gaps = np.array([[[-.2, .2, 1]], [[.1, .1, -1]], [[0, .3, 0]]])
        live = np.ones((3, 1), bool)
        mask, held, later = partition(gaps, live, np.array([True]))
        np.testing.assert_array_equal(mask['reversed'][:, 0], [True, False, False])
        self.assertEqual(float((later*held*mask['reversed']).sum()), -.5)
        gaps[0, 0, 2] = -1
        self.assertEqual(partition(gaps, live, np.array([True]))[1][0, 0], -.5)

    def test_partition_recovers_average_with_early_end_ties_and_absent_roots(self):
        gaps = np.zeros((4, 2, 3))
        gaps[:, 0] = [[.1, -.2, -1], [-.1, 1, 1], [.2, .3, 1], [.2, 0, 0]]
        live = np.zeros((4, 2), bool)
        live[:, 0] = [True, False, True, True]
        mask, held, later = partition(gaps, live, np.array([True, False]))
        for i, k in enumerate(['reversed', 'early', 'agreed', 'tied']):
            self.assertEqual(int(mask[k].sum()), 1)
            self.assertTrue(mask[k][i, 0])
        np.testing.assert_allclose(sum((m*held).mean(0) for m in mask.values()), [.25, 0])
        swapped, other, direction = partition(-gaps, live, np.array([True, False]))
        np.testing.assert_array_equal(swapped['reversed'], mask['reversed'])
        np.testing.assert_allclose(later*held, direction*other)
        gaps[0, 1, 2] = 1
        with self.assertRaises(ValueError):
            partition(gaps, live, np.array([True, False]))

    def test_probability_gain_is_distinct_from_preference_over_favorite(self):
        # B gained absolute mass, but A gained proportionately more.
        logits = np.log([[.4, .3, .3], [.64, .32, .04], [.2, .15, .65]])
        np.testing.assert_allclose(preference(logits, [0, 1]), [1/3-3/7, 0], atol=1e-15)


if __name__ == '__main__':
    unittest.main()
