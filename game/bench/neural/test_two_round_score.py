"""Synthetic execution and clustered uncertainty for the two-turn scorer."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import two_round_score as score


def game(i=0, grid='a', foe='medium'):
    issue = 'missing' if i % 4 == 3 else None
    choices = dict(base=0x80, fixed=0x88, release=0x40, second=0x48, third=0x48,
                   fourth=0x48, both=0x49, plain=0)
    if issue:
        choices = dict.fromkeys(choices, 0x80)
    r = dict(index=i, grid=grid, corp=foe, turn=3 if grid == 'a' else 6, issue=issue, choices=choices)
    for arm, code in choices.items():
        active = code & 0xf0 if i % 4 == 2 else code
        win = (i % 4 == 0 and active == 0x49) or (i % 4 == 1 and active == 0x40)
        r[arm] = dict(kind='terminal', winner='runner' if win else 'corp', steps=62, trace=str(active),
                      mains=[4, 0 if i % 4 == 2 else 4],
                      changes=[(active >> 4).bit_count(), (active & 15).bit_count()])
    return r


class TwoRoundScore(unittest.TestCase):
    def test_matched_turn_and_nonzero_common_fallback(self):
        row = game()
        self.assertEqual(score.check(row)['both'], (4, 9))
        row['choices']['third'] = 0x4c
        with self.assertRaisesRegex(ValueError, 'prefixes'):
            score.check(row)
        row = game(3)
        self.assertEqual(score.check(row)['plain'], (8, 0))
        row['choices']['plain'] = 0
        with self.assertRaisesRegex(ValueError, 'fallback'):
            score.check(row)

    def test_released_or_unreached_bits(self):
        row = game(2)
        used = score.check(row)
        self.assertEqual(used['both'], used['release'])
        row['both']['changes'][1] = 1
        with self.assertRaisesRegex(ValueError, 'changes'):
            score.check(row)
        row['both']['changes'][1] = 0
        row['both']['trace'] = 'different'
        with self.assertRaisesRegex(ValueError, 'replay'):
            score.check(row)

    def test_shared_caps_deals_and_families(self):
        keys = [((f'c{i//12}', f'r{i%12}'), i) for i in range(144)]
        rows = [game(i, grid, foe) for i in range(144) for grid in 'ab' for foe in score.FOES]
        for r in rows:
            if r['index'] == 2:
                for arm in ('both', 'release', 'second', 'third', 'fourth'):
                    r[arm].update(kind='invalid', winner=None)
        result = score.report(reversed(rows), keys)
        json.dumps(result, allow_nan=False)
        transfer = result['transfer']
        self.assertEqual((transfer['games'], transfer['eligible']), (576, 432))
        self.assertEqual(transfer['arms']['both']['caps'], 4)
        self.assertEqual(transfer['arms']['both']['applied_second'], 288)
        effect = transfer['effects']['both_vs_release']
        self.assertEqual((effect['gains'], effect['losses'], effect['cap_range_pp']), (144, 144, [0, 0]))
        self.assertEqual((effect['different_programs'], effect['changed'], effect['changed_first'],
                          effect['changed_second']), (432, 288, 0, 288))
        # Six identical copies of a registration provide no extra precision.
        for group in (result['all'], result['hard'], result['by_grid']['a']['guarded']):
            for key in ('paired95_pp', 'crossed95_pp'):
                self.assertEqual(effect[key], group['effects']['both_vs_release'][key])
        with self.assertRaisesRegex(ValueError, 'Missing'):
            score.report(rows[1:], keys)


if __name__ == '__main__':
    unittest.main()
