"""CPU checks of the E786 accepted-rollout adjustment and restart receipt."""
from copy import deepcopy
import json
from math import log, sqrt
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import balance_rule as rule


def history(side, result, p):
    # The final forced row has a larger advantage but must never count.
    rows = [np.array([1, 2, 0, 0, side], '<i2'), np.array([1, 1, 0, result, side], '<i2')]
    return SimpleNamespace(rows=rows, result=result, value_weights=None,
                           behavior=[(log(p), 0., None), (0., -result, None)],
                           advantages=np.array([result, 2*result], '<f4'),
                           returns=np.array([result, result], '<f4'))


def batch():
    # Reverse seat order in game two. The treatment computes just one pair
    # of scales over the whole batch, including the second game's loss.
    return [history(0, 1, .5), history(1, -1, .75),
            history(1, 1, .5), history(0, -1, .5)]


class BalanceRule(unittest.TestCase):
    def test_one_pair_of_scales_from_all_games_and_only_voluntary_advantages(self):
        seqs = batch()
        frozen = deepcopy(seqs)
        original = [s.advantages for s in seqs]
        control = rule.adjust(seqs, False)
        self.assertTrue(all(a is s.advantages for a, s in zip(original, seqs, strict=True)))
        receipt = rule.adjust(seqs, True)
        for side, expected in [('corp', .5), ('runner', .3125)]:
            self.assertEqual(control[side]['before'], control[side]['after'])
            self.assertEqual(control[side]['before'], receipt[side]['before'])
            self.assertAlmostEqual(receipt[side]['before'], expected)
            self.assertAlmostEqual(receipt[side]['scale'], sqrt(.8125/(2*expected)))
            self.assertAlmostEqual(receipt[side]['after'], .8125/2)
            self.assertEqual(receipt[side]['changed'], 2)
            self.assertEqual(receipt[side]['choices'], 2)
        for s, prior in zip(seqs, frozen, strict=True):
            scale = receipt[rule.SEATS[s.rows[0][4]]]['scale']
            self.assertEqual(s.advantages[0], np.float32(prior.result*scale))
            self.assertEqual(s.advantages[1:].tobytes(), prior.advantages[1:].tobytes())
            self.assertEqual(s.returns.tobytes(), prior.returns.tobytes())
            self.assertEqual(s.behavior, prior.behavior)
            np.testing.assert_equal(s.rows, prior.rows)

    def test_caps_and_zero_energy_identity(self):
        capped = rule.adjust([history(0, 1, .01), history(1, -1, .99)], True)
        self.assertEqual([capped[k]['scale'] for k in rule.SEATS], [.75, 1.5])
        for p in (1., .5):
            seqs = [history(0, -1, 1.), history(1, 1, p)]
            row = rule.adjust(seqs, True)
            for k in rule.SEATS:
                self.assertEqual(row[k]['scale'], 1.)
                self.assertEqual(row[k]['changed'], 0)

    def test_malformed_history_fails_before_replacement(self):
        for key in ('choice', 'value', 'credit', 'side', 'logp', 'pair'):
            with self.subTest(key=key):
                seqs = batch()
                last = seqs[-1]
                if key == 'choice':
                    last.rows[0][2] = 2
                elif key == 'value':
                    last.returns[-1] = .5
                elif key == 'credit':
                    last.advantages[0] = np.nan
                elif key == 'side':
                    last.rows[-1][4] = 1
                elif key == 'logp':
                    last.behavior[0] = (.1, 0., None)
                else:
                    seqs[-1] = history(0, 1, .5)
                old = [s.advantages for s in seqs]
                with self.assertRaises(ValueError):
                    rule.adjust(seqs, True)
                self.assertTrue(all(a is s.advantages for a, s in zip(old, seqs, strict=True)))

    def test_reject_changed_arm_counts_and_energy_on_readback(self):
        row = json.loads(json.dumps(rule.adjust(batch(), True), allow_nan=False))
        rule.check(row, True, 2, 4)
        for arm, games, choices in [(False, 2, 4), (True, 3, 4), (True, 2, 3)]:
            with self.assertRaises(ValueError):
                rule.check(row, arm, games, choices)
        for key, value in [('scale', 1.), ('before', .01), ('after', .51), ('changed', 0), ('choices', True)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                rule.check(dict(row, corp={**row['corp'], key: value}), True, 2, 4)

    def test_crossed_slots_keep_the_same_settings_per_parent(self):
        for name, seed, lane in [('balance-a', 1249, 1), ('balance-b', 1259, 0)]:
            left, right = [rule.assignment(seed, f'lane{i}', 'deals') for i in range(2)]
            self.assertEqual(left['parent'], rule.PARENTS[name])
            self.assertTrue(left['shared'])
            self.assertIs(left.pop('balanced'), lane == 0)
            self.assertIs(right.pop('balanced'), lane == 1)
            self.assertEqual(left, right)


if __name__ == '__main__':
    unittest.main()
