"""E1333. Preserve paired grids, rotated family assignments and all scheduled games."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_execution_score as score


def fixture():
    def group(i, grid, rival):
        row = dict(index=i, grid=grid, corp=rival)
        for arm in score.ARMS:
            row[arm] = dict(winner='corp', steps=10, counts=dict(live=3), roots=[])
        return row
    return [group(i, grid, rival) for i in range(144) for grid in 'ab'
            for rival in ('medium', 'guarded', 'hard')]


class Execution(unittest.TestCase):
    def test_rotated_runner_family_and_caps_on_full_transfer_panel(self):
        # Runner 1a starts at offset 0, 1b at 18. Shift each back once
        # per full pass of 24, touching each Corp family exactly once.
        runner_one = {0, 18, 47, 41, 70, 64, 93, 87, 116, 110, 139, 133}
        rows = fixture()
        for r in rows:
            if r['corp'] == 'hard':
                r['current']['winner'] = 'runner'
            elif r['index'] in runner_one:
                r['both'].update(winner='runner', counts=dict(live=5, sample=40),
                                 roots=[dict(turn=3, round=1), dict(turn=3, round=2)])
                r['current'].update(winner=None, steps=3000)
        result = score.report(rows)
        self.assertEqual((result['seed'], result['draws']), (1333, 10000))
        key = result['primary']
        self.assertEqual((result['primary_panel'], key), ('transfer', 'both_minus_current'))
        p = result['panels']
        change = p['transfer']['contrasts'][key]
        self.assertEqual((change['net'], change['games'], change['net_by_grid']), (48, 576, [24, 24]))
        self.assertEqual(p['hard']['contrasts'][key]['net'], -288)
        self.assertEqual(p['transfer']['arms']['current']['caps'], 48)
        cost = p['transfer']['arms']['both']
        self.assertEqual((cost['opportunities'], cost['games_with_opportunity']), (96, 48))
        self.assertEqual(cost['simulated_rows'], 48*40)
        self.assertEqual(cost['rows'], 48*45 + 528*3)
        self.assertAlmostEqual(cost['rows_per_game'], cost['rows']/576)
        np.testing.assert_allclose(change['leave_one_out_pp']['runner'], [0, 100/11])
        np.testing.assert_allclose(change['leave_one_out_pp']['corp'], [100/12, 100/12])
        self.assertGreater(change['paired95_pp'][0], 0)
        self.assertEqual(change['crossed95_pp'][0], 0)
        self.assertGreater(change['crossed95_pp'][1], change['paired95_pp'][1])

    def test_grid_cancellation_survives_every_resample(self):
        rows = fixture()
        for r in rows:
            if r['corp'] == 'medium':
                r['both' if r['grid'] == 'a' else 'current']['winner'] = 'runner'
        p = score.report(rows)['panels']['transfer']['contrasts']
        effect = p['both_minus_current']
        self.assertEqual((effect['gained'], effect['lost'], effect['net_by_grid']), (144, 144, [144, -144]))
        self.assertEqual(effect['paired95_pp'], [0, 0])
        self.assertEqual(effect['crossed95_pp'], [0, 0])
        self.assertEqual(p['current_minus_first']['pp'], 25)
        self.assertEqual(p['both_minus_greedy']['pp'], 25)

    def test_missing_or_repeated_groups_cannot_silently_reweight_a_deal(self):
        rows = fixture()
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            score.report(rows[:-1])
        with self.assertRaisesRegex(ValueError, 'Repeated'):
            score.report(rows[:-1] + rows[:1])


if __name__ == '__main__':
    unittest.main()
