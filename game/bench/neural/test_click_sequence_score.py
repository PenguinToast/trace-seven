"""Synthetic E1517 programs, held-out worlds and paired clusters."""
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import click_sequence_score as score


def game(i=0, grid='a', foe='medium'):
    missing = i % 3 == 2
    two = np.zeros((16, 4))
    two[8] = .25
    two[9] = .75
    choices = dict(plain=0, opening=8, root=8, second=8, third=8, joint=9, short=0, staged=9)
    if missing:
        choices = dict.fromkeys(choices, 0)
    row = dict(index=i, grid=grid, corp=foe, turn=3 if grid == 'a' else 6, choices=choices,
               issue='no-root' if missing else None, two=None if missing else two.tolist())
    for arm, mask in choices.items():
        win = (mask == 9 and i % 3 == 0) or (mask == 8 and i % 3 == 1)
        row[arm] = dict(winner='runner' if win else 'corp', kind='terminal', steps=37,
                        mains=0 if missing else 4, changes=mask.bit_count())
    return row


class ClickSequenceScore(unittest.TestCase):
    def test_freeze_before_evaluating_opposite_pair(self):
        two = np.zeros((16, 4))
        two[8] = .25
        two[9] = [1, 1, -1, -1]
        two[1] = [-.5, -.5, .5, .5]
        # Pair one picks 9 vs 8. Pair two picks 1 vs 0.
        np.testing.assert_array_equal(score.preview(two), [.3125, -.4375])
        np.testing.assert_array_equal(score.preview(None), [0, 0])

    def test_whole_deals_and_unchanged_fallback(self):
        rows = [game(i, grid, foe) for i in range(144) for grid in 'ab' for foe in score.FOES]
        result = score.report(reversed(rows))
        json.dumps(result, allow_nan=False)
        x = result['transfer']
        self.assertEqual((x['games'], x['eligible'], x['issues']), (576, 384, {'no-root': 192}))
        self.assertEqual(x['arms']['root']['applied_later'], 0)
        self.assertEqual(x['arms']['joint']['applied_later'], 384)
        self.assertEqual(x['arms']['joint']['reached_two_later'], 384)
        primary = x['effects']['joint_vs_root']
        self.assertEqual((primary['gains'], primary['losses'], primary['pp']), (192, 192, 0))
        # Six identical siblings per registration cannot narrow the interval.
        for group in (result['hard'], result['all'], result['by_grid']['b']['guarded']):
            self.assertEqual(group['effects']['joint_vs_root']['paired95_pp'], primary['paired95_pp'])
        rows[0] = rows[1]
        with self.assertRaisesRegex(ValueError, 'repeated'):
            score.report(rows)

    def test_caps_and_prefix_integrity(self):
        rows = [game(i) for i in range(144)]
        for arm in ('joint', 'staged'):
            rows[0][arm].update(kind='invalid', winner=None)
        # Program 9 differs from 8 only at click four, unreachable here.
        for arm in score.ARMS:
            rows[2][arm].update(kind='invalid', winner=None)
            if rows[3]['choices'][arm] in (8, 9):
                rows[3][arm].update(kind='invalid', winner=None, mains=3, changes=1)
        x = score.panel([(r, score.check(r)) for r in rows], np.ones((1, 144)))
        self.assertEqual(x['arms']['joint']['caps'], 3)
        self.assertEqual(x['arms']['joint']['applied_later'], 95)
        # A common fallback or an unreached suffix cannot affect a paired comparison.
        # Two original wins became caps. Only the first can change the comparison.
        self.assertEqual(x['effects']['joint_vs_root']['cap_range_pp'], [-200/144, -100/144])
        rows[0]['choices']['root'] = 0
        with self.assertRaisesRegex(ValueError, 'prefix'):
            score.check(rows[0])


if __name__ == '__main__':
    unittest.main()
