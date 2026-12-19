"""Offline paired-outcome tests. No training checkpoints required."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scorecard import TRANSFER
from test_scorecard import fixtures
from turnover import Grid, aggregate, measure, panel


class TurnoverTest(unittest.TestCase):
    def test_pair_by_index_and_seat_not_file_order(self):
        rows = [dict(r, deals='pilot-dev') for r in fixtures(3, TRANSFER, cached=True)]
        for r in rows:
            if r['runner'] == 'net':
                r['outcome']['steps'] += r['index']
        data = panel(rows[::-1], 'pilot', '2'*64, 3)
        self.assertEqual(data[1][0, 0].tolist(), [0, 1, 1])
        self.assertEqual(data[1][1, 2].tolist(), [0, 1, 1])
        self.assertEqual(data[2][1, 1].tolist(), [100, 101, 102])
        for broken in (rows[:-1], rows+[rows[-1]]):
            with self.assertRaises(ValueError):
                panel(broken, 'pilot', '2'*64, 3)
        with self.assertRaisesRegex(ValueError, 'Unexpected development panel'):
            panel(rows, 'another', '2'*64, 3)

    def test_changes_share_openings_and_exclude_past(self):
        # Opposite lane changes cancel on every opening. A row-wise bootstrap
        # would incorrectly infer uncertainty. Past wins cannot affect the interval.
        before = np.zeros((2, 2, 3, 3), dtype=int)
        after = np.zeros_like(before)
        before[0, 1, 0, 0] = after[1, 1, 0, 0] = 1
        before[1, 1, 1, 1] = after[0, 1, 1, 1] = 1
        after[:, 1, 2] = 1
        grid = Grid([0, 1, 2], np.array([list('abc'), list('xyz')]),
                    np.ones((2, 3, 3), dtype=int), before, after)
        r = measure(grid, grid, 'runner')
        self.assertEqual((r['games'], r['gains'], r['losses'], r['past_gain']), (12, 2, 2, 6))
        self.assertEqual(r['paired95_pp'], [0., 0.])
        self.assertEqual(r['agreement'], dict(common_gains=0, common_losses=0, opposite=2, correlation=-1.))
        self.assertIsNone(measure(grid, grid, 'corp')['agreement']['correlation'])
        self.assertNotIn('paired95_pp', aggregate([r, r]))

    def test_duration_rank_sensitivity_and_registration_mismatch(self):
        base = np.zeros((1, 2, 3, 3), dtype=int)
        end = base.copy()
        base[0, 0, 0, 0] = end[0, 0, 0, 2] = 1
        steps = np.array([[[1, 1, 2], [3, 2, 1], [2, 1, 3]]]*2)
        grid = Grid([0, 1, 2], np.array([list('abc'), list('xyz')]), steps, base, end)
        other = replace(grid, steps=steps[:, :, ::-1])
        r = measure(grid, other, 'corp')
        self.assertEqual(r['same_rival'], [-1, 0, 1])  # ties broken by deal index
        self.assertEqual(r['other_rival'], [1, 0, -1])
        self.assertEqual(r['other_grid'], [0, 1, -1])
        self.assertEqual(r['agreement'], {})
        self.assertEqual(aggregate([r])['families']['corp']['omit_one_pp'], [-25., 25.])
        with self.assertRaisesRegex(ValueError, 'changed registrations'):
            measure(grid, replace(other, lineup=[2, 1, 0]), 'corp')


if __name__ == '__main__':
    unittest.main()
