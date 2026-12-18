"""Business invariants for the offline, acting-seat structural ablation."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from input_probe import parts
from restore import frames
from structure_probe import GROUPS, variant


def position(full, focus=False, previous=None, forced=False):
    # Two identical roots in the same server. The full access points to
    # the second one. A sole legal run target points to the other server.
    board = np.zeros((7 + int(focus) + int(previous is not None), 32), np.int16)
    board[:6, :4] = [(4, 1, 0, 0), (0, 14, 1, 0), (2, 15, 1, 1),
                     (4, 16, 1, 1), (4, 16, 1, 2), (0, 14, 2, 0)]
    board[2:5, 21] = 2
    board[2, 16] = 1
    board[4, 15] = int(full and not focus)
    if focus:
        board[6, [0, 1, 4, 15]] = [7 if full else 4, 18, 1, 1]
    if previous is not None:
        board[-2, [0, 1, 3, 4, 5, 15, 16, 17]] = [*previous[:1], 22, *previous[1:],
                                                     14 if full else 27, 5, 0 if full else 2]
    board[-1, [0, 1, 2, 3, 7, 16, 17, 20, 21]] = [2, 24, 1, 1, 1, 1, 1, 3, 2]
    menu = np.zeros((1 if forced else 2, 36), np.int16)
    if forced:
        menu[0, 1] = 12
    else:
        menu[0, :3] = [board[6, 0], 112, 7] if focus else [4, 112, 5]
        if not focus:
            menu[0, 24:26] = [1, 2]
        menu[1, 1] = 4
        if full:
            menu[1, [3, 24]] = [6, 2]
    menu[:, [5, 21, 22, 23, 34]] = [1 if full else 2, 0 if full else 3,
                                     31 if full else -3, 7, 4 if full else 0]
    header = np.zeros(52, np.int16)
    header[:5] = [len(board), len(menu), -1, 0, 1]
    header[48] = 4 if full else 6
    return np.concatenate((header, board.ravel(), menu.ravel(), np.full(len(board), -1, np.int16)))


class StructureTest(unittest.TestCase):
    def test_physical_focus_replaces_access_with_duplicate_print_and_keeps_subroutine(self):
        rich, small = position(True), position(False, focus=True)
        frame, = frames([(rich, small)])
        row = variant(frame, 'links_now')
        state, board, moves = parts(row)
        self.assertEqual(board[:, 1].tolist(), [1, 14, 15, 16, 16, 14, 24])
        self.assertEqual(board[3:5, 15].tolist(), [0, 1])
        self.assertEqual(moves[:, [2, 3, 24, 25]].tolist(), [[5, 0, 1, 2], [0, 6, 2, 0]])
        self.assertEqual(board[board[-1, 20:22] - 1, 1].tolist(), [15, 14])
        self.assertEqual(moves[1, [5, 21, 22, 23, 34]].tolist(), [2, 3, -3, 7, 0])
        np.testing.assert_array_equal(state, parts(small)[0])
        np.testing.assert_array_equal(rich, position(True))
        np.testing.assert_array_equal(small, position(False, focus=True))

    def test_off_board_focus_inserts_or_replaces_with_its_own_print(self):
        for old in (False, True):
            frame, = frames([(position(True, focus=True), position(False, focus=old))])
            for group in GROUPS:
                row = variant(frame, group)
                self.assertEqual(row[2:4].tolist(), [-1, 0])
                self.assertTrue((row[-int(row[0]):] == -1).all())
                self.assertEqual(row.dtype, np.int16)
            _, board, actions = parts(variant(frame, 'links'))
            self.assertEqual(board[6:, 1].tolist(), [18, 24])
            self.assertEqual(actions[0, :3].tolist(), [7, 112, 7])
            self.assertEqual(board[actions[0, 2] - 1, 0], 7)

    def test_components_are_disjoint_and_joint_arms_hold_unrelated_fields_fixed(self):
        rich, small = position(True), position(False, focus=True)
        ref = parts(rich)[1]
        ref[1, [15, 16, 17, 18, 19, 22, 27, 31]] = [1, 4, 1, 2, 1, 5, 2, 1]
        ref[4, [11, 17, 18, 19, 22, 31]] = [1, 8, 1, 3, 5, 2]
        frame, = frames([(rich, small)])
        np.testing.assert_array_equal(variant(frame, 'compact'), small)
        for name, site, root in [
            ('visits', [0, 4, 1, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0]),
            ('stops', [0, 0, 0, 2, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0]),
            ('history', [0, 4, 1, 2, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0]),
            ('traversal', [1, 0, 0, 0, 0, 0, 2, 1], [0, 0, 0, 0, 0, 0]),
            ('face_flags', [0] * 8, [1, 0, 1, 3, 5, 2]),
            ('faces_history', [1, 4, 1, 2, 0, 0, 2, 1], [1, 0, 1, 3, 5, 2]),
            ('structure', [1, 4, 1, 2, 0, 0, 2, 1], [1, 0, 1, 3, 5, 2]),
        ]:
            _, board, menu = parts(variant(frame, name))
            self.assertEqual(board[1, [15, 16, 17, 18, 19, 22, 27, 31]].tolist(), site, name)
            self.assertEqual(board[4, [11, 17, 18, 19, 22, 31]].tolist(), root, name)
            self.assertEqual(board[4, 15], int(name == 'structure'), name)
            self.assertEqual(menu[0, 2], 5 if name == 'structure' else 7, name)

    def test_omitted_continues_keep_only_last_observed_choice_and_historical_coordinates(self):
        # First prompt is bypassed. After a play, two more bypasses span a
        # board change. No old pointer may acquire a meaning in the new menu.
        passed = (0, 12, 0, 0)
        chosen, reduced = (7, 4, 8, 3), (0, 4, 0, 0)
        pairs = [(position(True, previous=a, forced=skip),
                  position(False, focus=True, previous=b, forced=skip))
                 for a, b, skip in [(None, None, True), (passed, None, False),
                                    (chosen, reduced, True), (passed, reduced, True),
                                    (passed, reduced, False)]]
        first, last = [frame for frame in frames(pairs, True) if not frame.skip]
        self.assertFalse((parts(variant(first, 'links'))[1][:, 1] == 22).any())
        for group in ('links_previous', 'links', 'structure', 'links_now'):
            _, board, menu = parts(variant(last, group))
            previous, = board[board[:, 1] == 22]
            expected = reduced if group == 'links_now' else chosen
            self.assertEqual(tuple(previous[[0, 3, 4, 5]]), expected)
            self.assertEqual(previous[[15, 16, 17, 20, 21]].tolist(), [27, 5, 2, 0, 0])
            self.assertEqual(menu[1, 3], 0 if group == 'links_previous' else 6)

    def test_never_retarget_a_compact_fact_to_new_focus_at_same_slot(self):
        rich, small = position(True, focus=True), position(False, focus=True)
        parts(small)[1][-1, 20] = 7
        frame, = frames([(rich, small)])
        with self.assertRaisesRegex(ValueError, 'alias'):
            variant(frame, 'links')
        with self.assertRaisesRegex(ValueError, 'group'):
            variant(frame, 'unknown')


if __name__ == '__main__':
    unittest.main()
