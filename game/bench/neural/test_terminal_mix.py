"""CPU-only checks for the E772 actor treatment and its persisted receipt."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit
from terminal_mix import adjust, verify


def seat(side, result, *steps):
    rows = [np.array([1, n, n-1, result if i == len(steps)-1 else 0, side], '<i2')
            for i, (n, _) in enumerate(steps)]
    behavior = [(0., value, np.array([side, i], '<f4')) for i, (_, value) in enumerate(steps)]
    seq = Sequence(rows, result, behavior)
    credit(seq, .8, .95)
    return seq


def batch():
    # The first game has a sign reversal in each seat. Forced rows separate
    # the two decisions and follow the last decision. Reverse seat order in
    # the second game, where only Corp has a choice.
    return [seat(0, -1, (3, -.63), (1, .5), (2, .9), (1, -.75)),
            seat(1, 1, (2, .63), (1, -.5), (3, -.9), (1, .25)),
            seat(1, -1, (1, .5)), seat(0, 1, (1, -.25), (2, .4))]


class TerminalMix(unittest.TestCase):
    def test_only_voluntary_actor_credit_changes_in_each_seat(self):
        seqs = batch()
        original = deepcopy(seqs)
        arrays = [(s.rows, s.behavior, s.returns, s.advantages) for s in seqs]
        report = adjust(seqs, 2, 5)
        verify(json.loads(json.dumps(report, allow_nan=False)), 2, 5)
        for before, after, (rows, behavior, returns, advantages) in zip(original, seqs, arrays, strict=True):
            self.assertIs(after.rows, rows)
            self.assertIs(after.behavior, behavior)
            self.assertIs(after.returns, returns)
            np.testing.assert_equal(rows, before.rows)
            np.testing.assert_equal(behavior, before.behavior)
            self.assertEqual(returns.tobytes(), before.returns.tobytes())
            self.assertEqual(advantages.tobytes(), before.advantages.tobytes())
            expected = before.advantages.copy()
            for i, row in enumerate(before.rows):
                if row[1] > 1:
                    expected[i] = .9*float(expected[i]) + .1*(before.result-before.behavior[i][1])
            self.assertEqual(after.advantages.tobytes(), expected.tobytes())
        self.assertAlmostEqual(seqs[0].advantages[0], -.028)
        self.assertAlmostEqual(seqs[1].advantages[0], .028)
        for side, n, active in [('corp', 3, 2), ('runner', 2, 1)]:
            row = report[side]
            self.assertEqual((row['voluntary'], row['active_games'], row['changed'], row['flips']),
                             (n, active, 1, 1))
            self.assertAlmostEqual(row['terminal_squared'], .37**2 + 1.9**2 + (n-2)*.6**2)
            self.assertAlmostEqual(row['delta_squared'], .038**2)

    def test_reject_malformed_late_seat_without_partial_replacement(self):
        for fault in ('pair', 'outcome', 'seat', 'choice', 'forecast', 'credit', 'coverage', 'twice'):
            with self.subTest(fault=fault):
                seqs = batch()
                last = seqs[-1]
                if fault == 'pair':
                    seqs[-1] = seat(1, 1, (2, .4))
                elif fault == 'outcome':
                    seqs[-1] = seat(0, -1, (2, .4))
                elif fault == 'seat':
                    last.rows[0][4] = 1
                elif fault == 'choice':
                    last.rows[-1][2] = 2
                elif fault == 'forecast':
                    last.behavior[-1] = (0., np.nan, None)
                elif fault == 'credit':
                    last.returns[0] -= .1
                elif fault == 'twice':
                    adjust(seqs, 2, 5)
                old = [s.advantages for s in seqs]
                with self.assertRaises(ValueError):
                    adjust(seqs, 2, 4 if fault == 'coverage' else 5)
                self.assertTrue(all(a is s.advantages for a, s in zip(old, seqs, strict=True)))

    def test_readback_rejects_wrong_recipe_coverage_and_norms(self):
        row = adjust(batch(), 2, 5)
        for candidate, games, decisions in [(dict(row, mass=.05), 2, 5), (row, 1, 5), (row, 2, 4)]:
            with self.assertRaises(ValueError):
                verify(candidate, games, decisions)
        for key, value in [('active_games', True), ('flips', 2), ('changed', 0), ('rows', 2),
                           ('base_squared', np.nan), ('mixed_squared', .5),
                           ('terminal_squared', 3.), ('delta_squared', .002)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                verify(dict(row, corp={**row['corp'], key: value}), 2, 5)


if __name__ == '__main__':
    unittest.main()
