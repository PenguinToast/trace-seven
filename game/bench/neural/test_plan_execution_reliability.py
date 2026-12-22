"""Checks for E1357 using only synthetic, paired two-world decisions."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_execution_reliability as analysis


def row():
    root = dict(prefix='a'*64, turn=1, round=0, clicks=4, moves=[3, 1], greedy=1,
                kinds=['play', 'draw'], probability=[.2, .5], chosen=3)
    return dict(sample=dict(roots=[root]), **{
        arm: dict(roots=[dict(deepcopy(root), paths=[[0, 0], [1, 1]], chosen=1)])
        for arm in analysis.ARMS})


class Reliability(unittest.TestCase):
    def test_exchange_worlds_without_treating_them_as_independent_roots(self):
        paths = [[-.25, .25], [.5, -.25]]
        p = analysis.probe(paths)
        self.assertEqual(p, analysis.probe([v[::-1] for v in paths]))
        self.assertEqual((p['strict'], p['contradictory'], p['switches'], p['refuted']), (1, 1, 1, 1))
        # Only the first world switches. The second keeps the ordinary move.
        self.assertEqual((p['same_world_pp'], p['other_world_pp']), (18.75, -12.5))
        aligned = analysis.probe([[-1, -1], [1, 1]])
        self.assertEqual((aligned['supported'], aligned['other_world_pp']), (2, 100))

    def test_ties_keep_the_draw_and_invalid_reconstructions_fall_back_as_a_pair(self):
        tied = analysis.probe([[.25, 0], [.25, 1]])
        self.assertEqual((tied['strict'], tied['switches'], tied['tied'], tied['other_world_pp']),
                         (0, 1, 1, 0))
        missing = analysis.game([dict(paths=[[-1, 0], [1, None]])])
        self.assertEqual((missing['roots'], missing['unavailable'], missing['same_world_pp']), (1, 1, 0))
        for scores in ([[1], [0, 1]], [[0, 1], [None, 2]], [[True, 1], [0, 1]],
                       [[0, float('nan')], [0, 0]]):
            with self.subTest(scores=scores), self.assertRaisesRegex(ValueError, 'proposal scores'):
                analysis.probe(scores)

    def test_only_compare_the_same_history_and_ordinary_proposal(self):
        for name, value in [('prefix', 'b'*64), ('moves', [1, 3]), ('turn', 2),
                            ('probability', [.2, .6]), ('kinds', ['play', 'play'])]:
            changed = row()
            changed['both']['roots'][0][name] = value
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'Unmatched'):
                analysis.match(changed)
        changed = row()
        changed['short']['roots'].clear()
        with self.assertRaisesRegex(ValueError, 'opportunity'):
            analysis.match(changed)
        changed = row()
        changed['sample']['roots'][0]['chosen'] = 1
        with self.assertRaisesRegex(ValueError, 'ordinary'):
            analysis.match(changed)
        for arm in changed.values():
            arm['roots'][0]['moves'] = [1, 1]
        with self.assertRaisesRegex(ValueError, 'ordinary'):
            analysis.match(changed)

    def test_keep_both_grids_and_all_opponents_paired_including_zero_opportunity_games(self):
        rows = []
        for i in range(2):
            for grid in 'ab':
                for rival in analysis.FIELD:
                    group = row()
                    if i == 1 or rival == 'hard':
                        for arm in group.values():
                            arm['roots'].clear()
                    elif grid == 'a':
                        # A second, different root is descriptive in Short only.
                        group['short']['roots'].append(dict(paths=[[0, 0], [-1, -1]]))
                    rows.append(dict(index=i, grid=grid, corp=rival, **group))
        panels = analysis.summarize(rows, n=2, draws=500)
        first = panels['transfer']['common_first']
        self.assertEqual(first['games'], 8)
        arm = first['arms']['short']
        self.assertEqual((arm['games_with_root'], arm['roots'], arm['directions']), (4, 4, 8))
        self.assertEqual(arm['per_game']['other_world_pp'], dict(pp=25, paired95_pp=[0, 50]))
        self.assertEqual(first['both_minus_short']['other_world_pp']['paired95_pp'], [0, 0])
        later = panels['transfer']['realized']['arms']['short']
        self.assertEqual(later['per_game']['other_world_pp']['pp'], 18.75)
        self.assertAlmostEqual(later['per_root']['other_world_pp'], 100/3)
        hard = panels['hard']['common_first']['arms']['both']
        self.assertIsNone(hard['per_root']['other_world_pp'])
        self.assertEqual(hard['per_game']['other_world_pp']['pp'], 0)
        with self.assertRaisesRegex(ValueError, 'execution panel'):
            analysis.summarize([rows[1], *rows[1:]], n=2, draws=10)

    def test_scoring_rejects_unverified_source_even_with_complete_worker_receipts(self):
        with patch.object(analysis.source, 'load', return_value=([], {})) as load, \
             patch.object(analysis.scoring, 'report', return_value={}), \
             patch.object(analysis.source, 'execution', return_value={}), \
             self.assertRaisesRegex(ValueError, 'E1333 report'):
            analysis.verified(Path('closed'))
        load.assert_called_once_with(Path('closed'), analysis.PINS)


if __name__ == '__main__':
    unittest.main()
