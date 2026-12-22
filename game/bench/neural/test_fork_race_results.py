"""Regression checks for matched action-head estimates and event alignment."""
import unittest

import numpy as np

import fork_race_results as r


class RaceResults(unittest.TestCase):
    def test_padding_after_last_menu(self):
        roots = [None, {'future': [[.8], [-.4, -.8]]}]
        expected = [[[1., 1., 1.], [1., 1., 1.]], [[.9, 0., 0.], [.3, .1, 1.]]]
        np.testing.assert_allclose(r.values(roots, np.array([[1, 1], [0, 1]])), expected)

    def test_agreement_keeps_separate_turns_and_excludes_unmatched(self):
        events = [(0, 0, 0, 0, 10, 7), (0, 0, 0, 1, 12, 8), (0, 0, 1, 0, 14, 6),
                  (0, 1, 0, 0, 12, 7), (0, 1, 1, 0, 17, 8), (1, 1, 1, 0, 7, 7)]
        np.testing.assert_array_equal(r.agreement(events), [[1, 1, 2], [0, 1, 2]])

    def test_only_training_labels_reach_fit_and_only_archived_repeats_score(self):
        ids = np.tile(np.arange(430), 4)
        slots = np.repeat(np.arange(4), 430)
        active = np.ones_like(ids, dtype=bool)
        held = ids % 3 == 0
        x = np.ones((len(ids), 1))
        scores = np.zeros((4, len(ids), 2, 3))
        # Only the fresh selector learns to pick B at the first horizon.
        scores[:3, :, 0] = 1.
        scores[3, :, 1, 0] = 1.
        initial = r.predictions(ids, active, x, scores)
        scores[:, held] = 0.
        scores[1:3, :, 1, -1][:, held] = 1.
        scores[:, ids == 428] = 0.
        np.testing.assert_equal(initial, r.predictions(ids, active, x, scores))
        result = r.transfer(ids, slots, active, x, scores)
        self.assertEqual(result['heads']['one']['net'], [0, 0, 0, 1152])
        self.assertEqual(result['heads']['two']['net'], [0]*4)
        self.assertEqual(result['heads']['one']['win_points']['difference']['mean'], 100.)
        # Neither the initial nor fresh held suffix is the evaluation set.
        for i in (0, 3):
            scores[i, held, 0, -1] = 1.
        self.assertEqual(r.transfer(ids, slots, active, x, scores), result)


if __name__ == '__main__':
    unittest.main()
