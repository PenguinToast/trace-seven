"""Explicit history remains seat-visible and never reuses a current answer."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from input_probe import parts
from pass_facts import split_rows
from restore import frames
from test_structure_probe import position


def histories():
    last = (0, 12, 0, 0)
    first = (position(True, forced=True), position(False, forced=True))
    rich = position(True, focus=True, previous=last)
    compact = position(False, focus=True)
    observed = position(False, focus=True, previous=last)
    board = parts(observed)[1]
    board[1, 16:18] = [1, 1]
    board[3, 17] = 2
    return (list(frames([first, (rich, compact)], True))[-1],
            list(frames([first, (rich, observed)]))[-1])


class PassFactsTest(unittest.TestCase):
    def test_last_and_history_change_independently_across_initial_pass(self):
        skip, seen = histories()
        groups = split_rows(skip, seen)
        for k, row in groups.items():
            _, board, actions = parts(row)
            self.assertEqual(board[-1, 1], 24)
            self.assertEqual(board[board[-1, 20:22] - 1, 1].tolist(), [15, 14])
            self.assertTrue(np.array_equal(actions, parts(skip.small)[2]))
            self.assertEqual(board[board[:, 1] == 22, 3].tolist(), [12] if k in ('last', 'explicit') else [])
            self.assertEqual(board[[1, 3], 17].tolist(), [1, 2] if k in ('history', 'explicit') else [0, 0])
            self.assertTrue((row[-len(board):] == -1).all())

    def test_action_or_public_face_changes_cannot_hide_in_run_counts(self):
        for index in (1, 2):
            skip, seen = histories()
            parts(seen.small)[index][0, 0] += 1
            with self.assertRaisesRegex(ValueError, 'Unexplained'):
                split_rows(skip, seen)

    def test_no_crossing_traces_or_importing_hidden_labels(self):
        skip, seen = histories()
        seen.small[-1] = 1
        with self.assertRaises(ValueError):
            split_rows(skip, seen)
        skip, seen = histories()
        with self.assertRaises(ValueError):
            split_rows(skip, list(frames([(position(True), position(False))]))[0])


if __name__ == '__main__':
    unittest.main()
