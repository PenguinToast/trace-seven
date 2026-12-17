"""Restoring a fact must preserve its seat, destination and causal history."""
import sys
from pathlib import Path
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from distill import epoch
from input_probe import parts
from restore import GROUPS, frames, prepare, restored, variant
from test_belief_loss import learner


def position(rich, side=1, previous=None, forced=False):
    # The full focus and compact access have different meanings at the
    # same address. A run fact names the ice. A funding fact names focus.
    board = np.zeros((9 if rich else 5, 32), np.int16)
    board[:5, :4] = [(1, 1, 0, 0), (3, 2, 0, 0), (0, 14, 1, 0),
                     (2, 15, 1, 1), (1 if rich else 3, 18, 0, 0)]
    board[3, [16, 21]] = [1, 3]
    if rich:
        board[5, :9] = [2, 24, 1, 1, 0, 0, 1, 1, 3]
        board[5, [16, 17, 20, 21]] = [1, 1, 4, 3]
        board[6, [1, 20, 21]] = [25, 4, 3]
        board[7, [1, 20]] = [26, 5]
        board[8, [1, 20, 21]] = [23, 4, 3]
    if previous:
        last = np.zeros((1, 32), np.int16)
        last[0, [1, 3, 15, 16]] = [22, previous, previous + 3 if rich else 0, 5]
        board = np.concatenate((board, last))
    menu = np.zeros((1 if forced else 2, 36), np.int16)
    menu[:, 1] = [12] if forced else [8, 12]
    menu[0, 2:4] = [5 if rich else 0, 4]
    if rich:
        menu[0, 22:24] = [11, 5]
    head = np.zeros(52, np.int16)
    head[:5] = [len(board), len(menu), -1, 0, side]
    if rich:
        head[48:50] = [8, 9]
    return np.concatenate((head, board.ravel(), menu.ravel(), np.full(len(board), -1, np.int16)))


class RestorationTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_visible_subs_and_labels_preserve_target_rows_and_hide_focus(self):
        full, small = position(True), position(False)
        frame, = frames([(full, small)])
        for group in GROUPS:
            row = variant(frame, group)
            self.assertEqual(row[2:4].tolist(), [-1, 0])
            self.assertTrue((row[-int(row[0]):] == -1).all())
            self.assertEqual(parts(row)[2][:, 1].tolist(), [8, 12])
        s, b, a = parts(variant(frame, 'text_subroutines'))
        self.assertEqual(s[44:46].tolist(), [8, 9])
        self.assertEqual(a[0, 22:24].tolist(), [11, 5])
        self.assertEqual(b[:, 1].tolist(), [1, 2, 14, 15, 18, 24])
        self.assertEqual(a[0, 2:4].tolist(), [0, 4])
        self.assertEqual(b[b[-1, 20:22] - 1, 1].tolist(), [15, 14])
        self.assertEqual(b[-1, 6:9].tolist(), [1, 1, 3])
        self.assertEqual(parts(variant(frame, 'substructure'))[1][-1, 6:9].tolist(), [1, 0, 0])
        labels, structure, _ = parts(variant(frame, 'text_substructure'))
        self.assertEqual(labels[44:46].tolist(), [8, 9])
        self.assertEqual(structure[-1, 6:9].tolist(), [1, 0, 0])
        self.assertEqual(parts(variant(frame, 'other_facts'))[1][:, 1].tolist(), [1, 2, 14, 15, 18, 25, 23])
        _, links, moves = parts(variant(frame, 'board_links'))
        self.assertEqual(links[moves[0, 2]-1, 0], 1)
        np.testing.assert_array_equal(full, position(True))
        np.testing.assert_array_equal(small, position(False))

    def test_run_history_uses_only_visible_fields_and_subroutine_replacement_is_idempotent(self):
        full, small = position(True), position(False)
        for row in (full, small):
            parts(row)[1][1, 1] = 16
        state, pieces, _ = parts(full)
        state[28:38] = [1, 0, 1, 0, 5, 4, 3, 2, 1, 1]
        pieces[1, 17] = 6
        pieces[2, 16:20] = [4, 1, 2, 1]
        frame, = frames([(full, small)])
        rich = variant(frame, 'text_subroutines')
        ready, = frames([(full, rich)])
        np.testing.assert_array_equal(variant(ready, 'text_subroutines'), rich)
        restored_state, board, _ = parts(variant(ready, 'run_history'))
        self.assertEqual(restored_state[28:38].tolist(), [1, 0, 1, 0] + [0] * 6)
        self.assertEqual(board[1, 17], 6)
        self.assertEqual(board[2, 16:20].tolist(), [4, 1, 2, 0])
        self.assertEqual(board[:, 1].tolist(), [1, 16, 14, 15, 18, 24])
        self.assertFalse(parts(variant(ready, 'root_age'))[1][2, 16:19].any())
        self.assertFalse(parts(variant(ready, 'server_history'))[0][28:32].any())

    def test_invalid_pointers_and_privileged_fields_are_rejected(self):
        for column, value in [(20, 5), (20, 3), (21, 4), (0, 3), (16, 2)]:
            full = position(True)
            parts(full)[1][5, column] = value
            with self.assertRaises(ValueError):
                list(frames([(full, position(False))]))
        for index, value in [(2, 0), (3, 1), (-1, 1)]:
            small = position(False)
            small[index] = value
            with self.assertRaises(ValueError):
                list(frames([(position(True), small)]))

    @torch.inference_mode()
    def test_bypassed_continues_do_not_replace_student_memory_or_previous_labels(self):
        net, _ = learner()
        net.eval()
        pairs = [(position(True), position(False)),
                 (position(True, previous=8, forced=True), position(False, previous=8, forced=True)),
                 (position(True, previous=12, forced=True), position(False, previous=8, forced=True)),
                 (position(True, previous=12), position(False, previous=8))]
        data, counts = prepare(net, {(0, 1): pairs}, True, size=1)
        self.assertEqual(counts['runner']['skipped'], 2)
        self.assertEqual(counts['runner']['subroutine'], 4)
        self.assertEqual(counts['runner']['unmatched_other_facts'], 4)
        full = list(restored(data[0], 'full'))
        self.assertEqual(len(full), 4)
        self.assertEqual(epoch(net, [full])['runner']['kl'], 0.)
        student = list(restored(data[0], 'previous_caption'))
        self.assertEqual(len(student), 2)
        last = parts(student[-1][0][0])[1][-1]
        self.assertEqual(last[[1, 3, 15, 16]].tolist(), [22, 8, 11, 5])
        self.assertEqual(epoch(net, [student])['runner']['decisions'], 2)
        self.assertEqual(parts(pairs[-1][0])[1][-1, 15], 15)


if __name__ == '__main__':
    unittest.main()
