"""Tests of masked physical observations and signed branch comparisons."""
import unittest

import numpy as np

from future_board import physical, contrast
from hindsight_board import changes
from outcome_capture import aggregate, FEATURES


class FutureBoard(unittest.TestCase):
    def test_board_omits_action_text_and_facedown_identity_and_tracks_hosted_cards(self):
        board = np.zeros((5, 32), dtype=int)
        board[:, 1] = [13, 17, 22, 17, 15]
        board[1, 20], board[3, 20] = 1, 3
        board[4, [0, 2, 3, 6]] = 23, 7, 3, 1
        original = physical(board)
        self.assertEqual(len(original), 3)
        board[4, 0] = 300
        board[4, 2] += 1
        board[2, 0] += 40
        board[3, 0] += 1
        board[:, 8] += 3
        self.assertEqual(original, physical(board))
        board[1, 10] = 2
        self.assertNotEqual(original, physical(board))
        fields = aggregate(np.zeros(48, dtype=int), board)
        self.assertEqual(fields[len(FEATURES):], [1, 1, 0, 1, 0, 1, 0, 0, 2])

    def test_reversed_effect_gives_a_negative_cross_draw_product(self):
        a = dict(pieces=[[13], [13]])
        b = dict(pieces=[[13], [15]])
        self.assertEqual(contrast([a, b, b, a], 1), (-2, 2))
        self.assertEqual(contrast([a, b, a, b], 1), (2, 2))

    def test_no_terminal_transition_is_manufactured(self):
        a = np.array([[0, 1], [2, 1]])
        np.testing.assert_allclose(changes(a), [[1, np.arcsinh(2), 0], [0, 0, 0]])
        np.testing.assert_array_equal(changes(a[:1]), [[0, 0, 0]])


if __name__ == '__main__':
    unittest.main()
