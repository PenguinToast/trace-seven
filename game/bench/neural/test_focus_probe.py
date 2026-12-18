"""The recurrent comparison must never select a different copy or use a hidden print."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from focus_probe import align, apply_edits, apply_targets
from focus_suite import summarize
from input_probe import parts
from test_structure_probe import position


class FocusProbeTest(unittest.TestCase):
    def test_explicit_access_uses_visible_tool_instead_of_synthetic_card(self):
        small = position(False, focus=True)
        _, board, menu = parts(small)
        menu[0, 1] = 113
        old = [4, 7, 0, 0, 0]
        edit = [2, 0, old, [9, 3, 0, 1, 1]]
        for zone in (12, 13, 17):
            board[2, :2] = (9, zone)
            changed = apply_edits(small, [edit])
            self.assertEqual(parts(changed)[2][0, [0, 2, 3, 24, 25]].tolist(), edit[-1])
        for col, n in ((0, 5), (1, 16)):
            board[6, col] = n
            with self.assertRaisesRegex(ValueError, 'access tool'):
                apply_edits(small, [edit])
            board[6, col] = (4, 18)[col]
        menu[0, 1] = 1
        with self.assertRaisesRegex(ValueError, 'access tool'):
            apply_edits(small, [edit])

    def test_sparse_edit_is_aligned_to_the_acting_seat_and_original_menu(self):
        full, small = position(True), position(False)
        prior = small.copy()
        old, new = [0] * 5, [4, 5, 0, 1, 2]
        edit = [0, 0, 2, 1, old, new]

        def seat(changes):
            return dict(steps=bool(changes), links=dict(options=2 * len(changes),
                        wrong_patch=0, regressed=0, patched=len(changes), edits=changes))

        report = dict(games=1, steps=1, corp=seat([]), runner=seat([edit]))
        rows = [((0, 1), full, small)]
        _, changed, voluntary = align(rows, report)
        self.assertEqual(voluntary['rust']['runner'], 1)
        np.testing.assert_array_equal(small, prior)
        expected = small.copy()
        parts(expected)[2][1, [0, 2, 3, 24, 25]] = new
        np.testing.assert_array_equal(changed[id(small)]['rust'], expected)
        edit[1] = 1
        with self.assertRaisesRegex(ValueError, 'Unaligned'):
            align(rows, report)
        edit[1] = 0
        with self.assertRaisesRegex(ValueError, 'Unaligned'):
            align(rows, dict(report, corp=seat([edit]), runner=seat([])))

    def test_independent_source_and_target_preserve_destination_priority(self):
        small = position(False)
        old = [0] * 5
        source = apply_edits(small, [[2, 1, old, [4, 5, 0, 1, 2]]])
        target = [[2, 1, old, [0, 0, 6, 2, 0]]]
        both = apply_targets(small, target, source)
        self.assertEqual(parts(both)[2][1, [0, 2, 3, 24, 25]].tolist(), [4, 5, 6, 2, 0])
        self.assertEqual(parts(source)[2][1, [0, 2, 3, 24, 25]].tolist(), [4, 5, 0, 1, 2])
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            apply_targets(small, target * 2)
        with self.assertRaisesRegex(ValueError, 'destination'):
            apply_targets(small, [[2, 1, old, [0, 0, 5, 1, 2]]])

    def test_ordering_subject_uses_an_explicit_visible_heap_copy(self):
        small = position(False)
        _, board, menu = parts(small)
        board[2, :4] = [4, 8, 0, 0]
        edit = [2, 1, [0] * 5, [0, 0, 3, 0, 0]]
        with self.assertRaisesRegex(ValueError, 'destination'):
            apply_targets(small, [edit])
        menu[1, 1] = 43
        self.assertEqual(parts(apply_targets(small, [edit]))[2][1, 3], 3)
        board[2, 0] = 0
        with self.assertRaisesRegex(ValueError, 'destination'):
            apply_targets(small, [edit])

    def test_chunk_rejects_a_missing_step_or_repeated_prediction(self):
        empty = dict(options=2, menus=1, source=0, target=0, coordinates=0)
        stats = dict(options=2, patched=0, repaired=0, wrong_patch=0, regressed=0, edits=[],
                     before=empty, after=empty)
        change = [1, 1, 2, 0, [0] * 5, [0, 0, 6, 2, 0]]
        two = dict(stats, patched=1, repaired=1, edits=[change], after=dict(empty, options=1))
        result = dict(passed=True, games=1, steps=2, corp=dict(steps=1, links=stats, targets=stats),
                      runner=dict(steps=1, links=stats, targets=two))
        checked = [dict(steps=3), dict(steps=2)]
        self.assertEqual(summarize(result, checked, 1)['runner_targets_repaired'], 1)
        with self.assertRaisesRegex(ValueError, 'archived steps'):
            summarize(result, checked, 0)
        two.update(patched=2, repaired=2, edits=[change, change], after=dict(empty, options=0))
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            summarize(result, checked, 1)

    def test_rejects_wrong_print_hidden_card_overwrite_and_wrong_coordinates(self):
        small = position(False)
        edit = [2, 1, [0] * 5, [4, 5, 0, 1, 2]]
        for bad in ([2, 0, *edit[2:]], [2, 1, edit[2], [7, 5, 0, 1, 2]],
                    [2, 1, edit[2], [4, 4, 0, 1, 2]], [2, 1, edit[2], [4, 5, 6, 1, 2]]):
            with self.assertRaises(ValueError):
                apply_edits(small, [bad])
        with self.assertRaises(ValueError):
            apply_edits(small, [edit, edit])
        parts(small)[1][4, 0] = 0
        with self.assertRaisesRegex(ValueError, 'visible'):
            apply_edits(small, [edit])
