"""Paired games, control seats and deck-level uncertainty in E1467."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_rivals_score as score


def games():
    tables = []
    for _ in range(score.study.DRAWS):
        table = {}
        for r, s, fixed in score.study.jobs():
            for k in (('control',) if fixed else score.ARMS):
                table[r, s, k] = [
                    dict(deal=i, steps=50, passes=2, winner='corp', digest=f'{i:064x}')
                    for i in range(24)]
        tables.append(table)
    return tables


class PairedDevelopment(unittest.TestCase):
    def test_follow_requires_the_entire_baseline_and_both_endpoints(self):
        with TemporaryDirectory() as tmp, patch.object(score.study, 'ROOT', Path(tmp)), \
                patch.object(score.wide, 'folder', return_value=Path(tmp)/'left'), \
                patch.object(score.classic, 'folder', return_value=Path(tmp)/'right'):
            for draw in range(score.study.DRAWS):
                path = Path(tmp)/f'draw-{draw}'
                path.mkdir()
                for rival, seat, fixed in score.study.jobs():
                    key = 'control' if fixed else score.wide.ORIGIN
                    (path/f'{rival}-{seat}-{key}.json').touch()
            for d in ('left', 'right'):
                self.assertFalse(score.ready())
                (Path(tmp)/d).mkdir()
                (Path(tmp)/d/'verified.json').touch()
            self.assertTrue(score.ready())
            (path/'guarded-runner-control.json').unlink()
            self.assertFalse(score.ready())

    def test_separate_seat_control_except_hard_mirror(self):
        data = games()
        self.assertEqual(score.study.summary(data)['games'], 2208)
        self.assertEqual(score.wins(data,'runner','hard','control').sum(), 0)
        self.assertEqual(score.wins(data,'corp','hard','control').sum(), 96)
        data[1]['medium','runner','control'][2]['winner'] = 'runner'
        self.assertEqual(score.wins(data,'corp','medium','control').sum(), 96)
        self.assertEqual(score.wins(data,'runner','medium','control').sum(), 1)
        del data[3]['guarded','corp','ordinary']
        with self.assertRaisesRegex(ValueError, 'incomplete'):
            score.contrasts(data, True)

    def test_cluster_all_repeated_deals_and_opponents_of_one_matchup(self):
        data = games()
        for table in data:
            for foe in score.TRANSFERS:
                table[foe,'runner','wide'][10]['winner'] = 'runner'
        report = score.contrasts(data, True)
        s = report['measures']['runner']['transfer']
        self.assertEqual(s['expanded']['games'], 128)
        self.assertEqual(s['standard']['wins']['wide'], 0)
        self.assertEqual(s['historical']['wins']['wide'], 8)
        diff = s['expanded']['differences']['wide-ordinary']
        self.assertEqual(diff['gained'], 8)
        self.assertEqual(diff['net_by_draw'], [2]*4)
        self.assertEqual(diff['points'], 6.25)
        self.assertEqual(diff['paired_95'][0], 0)
        self.assertLessEqual(report['expanded_transfer_joint_95']['runner'][1], 0)
        self.assertEqual(report['measures']['runner']['hard']['expanded']['wins']['wide'], 0)
