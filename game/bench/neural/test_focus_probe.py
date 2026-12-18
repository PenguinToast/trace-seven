"""The recurrent comparison must never select a different copy or use a hidden print."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from focus_probe import align, apply_edits
from input_probe import parts
from test_structure_probe import position


class FocusProbeTest(unittest.TestCase):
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
        self.assertEqual(voluntary['runner'], 1)
        np.testing.assert_array_equal(small, prior)
        expected = small.copy()
        parts(expected)[2][1, [0, 2, 3, 24, 25]] = new
        np.testing.assert_array_equal(changed[id(small)], expected)
        edit[1] = 1
        with self.assertRaisesRegex(ValueError, 'Unaligned'):
            align(rows, report)
        edit[1] = 0
        with self.assertRaisesRegex(ValueError, 'Unaligned'):
            align(rows, dict(report, corp=seat([edit]), runner=seat([])))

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
