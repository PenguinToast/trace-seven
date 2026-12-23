"""E1518 tests for planning across the intervening Corp turn."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import two_round_choice as q


class TwoRoundChoice(unittest.TestCase):
    def test_only_wait_on_missing_previews(self):
        q.wait_for_preview(Path(__file__), -1)
        with self.assertRaises(ValueError):
            q.wait_for_preview(Path(__file__).with_suffix('.missing'), -1)

    def test_allow_next_turn_to_change_this_turn(self):
        early = np.zeros((16, 4))
        early[7] = .75
        early[10] = .5
        starts, base = q.retain(early)
        self.assertEqual((starts, base), ([7, 10], 7))
        late = np.zeros_like(early)
        late[1] = .6
        late[8+7] = .7
        late[8+6] = [1, 1, 0, 0]
        self.assertEqual(q.select(starts, base, late),
                         dict(base=0x70, fixed=0x78, release=0xA0, second=0xA8, third=0xAC,
                              fourth=0xAE, both=0xAF, plain=0))

    def test_ties_and_failed_extension_keep_the_known_turn(self):
        late = np.zeros((16, 4))
        masks = q.select([2, 11], 11, late)
        self.assertEqual(masks['both'], 0xB0)
        self.assertEqual(masks['plain'], 0)
        self.assertEqual(set(q.select([2, 11], 11, None).values()), {0xB0})
        late[9, 0] = np.inf
        with self.assertRaises(ValueError):
            q.select([2, 11], 11, late)
        with self.assertRaises(ValueError):
            q.select([3, 13], 8, None)

    def test_round_boundary_depends_only_on_actual_turn_and_menu(self):
        main = dict(side='runner', count=2, main=True, ownTurn=0, turn=4)
        self.assertEqual(q.visit(main, 3), 1)
        self.assertEqual(q.visit(dict(main, turn=3), 3), 0)
        for fields in [dict(side='corp'), dict(count=1, ownTurn=1), dict(main=False), dict(turn=5)]:
            self.assertIsNone(q.visit({**main, **fields}, 3))
        self.assertEqual(q.applied(0xF6, [1, 3]), (8, 6))
        self.assertEqual(q.applied(0xFF, [6, 0]), (15, 0))

    def test_no_outcome_difference_before_the_first_realized_deviation(self):
        fields = dict(index=5, grid='a', turn=3, corp='guarded', root_info=dict(moves=[3, 2]))
        choices = dict.fromkeys(q.ARMS, 0)
        choices['both'] = 1
        item = dict(mains=[3, 2], changes=[0, 0], trace='equal')
        real = dict(**fields, **dict.fromkeys(q.ARMS, item))
        rows = [dict(**fields, choices=choices)]
        self.assertEqual(len(q.join(rows, [real])), 1)
        with self.assertRaises(ValueError):
            q.join(rows, [dict(real, both=dict(item, trace='drift'))])


if __name__ == '__main__':
    unittest.main()
