"""Eligibility for the staged E364 delivery kernel."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from link_trial import inspect_links


def table(sizes):
    info = np.zeros((len(sizes), 6), np.int64)
    info[:, 0] = 1 + np.cumsum([0, *sizes[:-1]])
    info[:, 1] = sizes
    return np.zeros((1 + sum(sizes), 32), np.int16), info


class StagedLinks(unittest.TestCase):
    def test_guard_applies_to_each_destination_and_includes_null_self(self):
        board, info = table([2, 37, 37])
        board[3:34, 20:22] = 1
        board[40:71, 20] = 1
        self.assertEqual(inspect_links(board, info), (31, 31))
        board[3:34, 21] = 37
        with self.assertRaisesRegex(ValueError, 'Wide link'):
            inspect_links(board, info)
        board[39, 21] = 2
        self.assertEqual(inspect_links(board, info), (31, 31))

    def test_row_and_chunk_boundaries_never_share_destinations(self):
        board, info = table([1]*8192 + [2, 1])
        board[1:, 21] = 1
        board[8193, 20] = 2
        self.assertEqual(inspect_links(board, info), (2, 2))
        for index, slot in ((8192, 2), (8193, 3), (8195, -1)):
            board[index, 21] = slot
            with self.assertRaisesRegex(ValueError, 'outside'):
                inspect_links(board, info)
            board[index, 21] = 1
        info[-1, 0] -= 1
        with self.assertRaisesRegex(ValueError, 'Discontinuous'):
            inspect_links(board, info)


if __name__ == '__main__':
    unittest.main()
