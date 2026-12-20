import sys
import unittest
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from format_transfer import projections, resample, summarize


class FormatTransferTest(unittest.TestCase):
    def test_repeated_matchup_in_opposite_format_cannot_enter_its_own_direction(self):
        # Both formats have one slot per matchup. Two lanes per slot.
        ids = np.tile(np.arange(15), 2)
        standard = np.arange(len(ids)) < 15
        vectors = np.stack((np.eye(15)[ids], 2*np.eye(15)[ids]))
        weights = resample(ids, 150)
        np.testing.assert_array_equal(weights[:, :15], weights[:, 15:])
        scores = projections(ids, standard, vectors, vectors, weights)
        np.testing.assert_array_equal(scores, 0)
        np.testing.assert_array_equal(summarize(scores)['terminal']['all']['standard_minus_open']['paired95'], 0)

    def test_balance_by_games_after_resampling_then_normalize_the_whole_direction(self):
        # One Standard and three Open games per fold. Both lanes have the
        # same gradients and different outcomes with a known two-lane mean.
        ids = np.arange(20)
        standard = ids < 5
        x = np.where(standard[:, None], [2., 0.], [0., 1.])
        target = np.where(standard[:, None], [1., 0.], [0., 1.])
        # Draw 1 has equal counts across formats. Draw 2 starts with one
        # format overrepresented in just one fold.
        weights = np.stack((np.ones(20), np.where(standard, 3., 1.), np.where(ids == 0, 9., 1.)))
        v = projections(ids, standard, np.stack((x, x)), np.stack((target*2, target*0)), weights)
        balanced = np.array([2., 1.])/np.sqrt(5)
        np.testing.assert_allclose(v[:, 1, 1:, 1], np.tile(balanced, (3, 1)))
        np.testing.assert_allclose(v[0, 0, 1:, 1], np.array([2., 3.])/np.sqrt(13))
        np.testing.assert_allclose(v[1, 0], v[1, 1])
        np.testing.assert_allclose(v[0, 2:, 1:, 1], np.eye(2))
        self.assertAlmostEqual(v[0, 1, 0, 1], (balanced[0]+3*balanced[1])/4)
        self.assertAlmostEqual(v[2, 1, 0, 1], (13*balanced[0]+15*balanced[1])/28)
        # The nine copies of slot 0 are held out together. Its direction
        # sees the ordinary ratio while all other Standard games see 1:1.
        self.assertAlmostEqual(v[2, 0, 1, 1], (9*2/np.sqrt(13)+4*balanced[0])/13)


if __name__ == '__main__':
    unittest.main()
