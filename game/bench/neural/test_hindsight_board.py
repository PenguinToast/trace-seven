"""Seat boundaries and visibility for the physical hindsight targets."""
import unittest

import numpy as np

from hindsight_board import changes
from outcome_capture import aggregate, FEATURES


class PhysicalObservationTests(unittest.TestCase):
    def test_no_target_past_the_last_voluntary_choice(self):
        raw = np.array([[0, 2], [1, 4], [2, 1]])
        diff = changes(raw)
        np.testing.assert_array_equal(diff[:, 0], [1, 1, 0])
        np.testing.assert_allclose(diff[:-1, 1:], np.diff(np.arcsinh(raw.astype(float)), axis=0))
        np.testing.assert_array_equal(diff[-1], [0, 0, 0])
        np.testing.assert_array_equal(changes(raw[:1]), [[0, 0, 0]])

    def test_installed_counts_and_marks_ignore_off_board_cards_and_labels(self):
        state = np.arange(48)
        board = np.zeros((5, 32), dtype=np.int16)
        board[:, 1] = [13, 15, 16, 17, 17]
        board[3:, 20] = [1, 0]
        board[:, 6] = [0, 1, 0, 0, 1]
        board[0, 5] = board[1, 7] = board[2, 9] = board[3, 10] = 2
        expected = list(FEATURES)+[1, 1, 1, 1, 2, 1, 2, 2, 2]
        self.assertEqual(aggregate(state, board), expected)
        board[:, 0] = [7, 5, 4, 12, 45]
        board[:, 8] = 9
        self.assertEqual(aggregate(state, board), expected)
