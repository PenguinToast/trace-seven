"""E1320. Paired inference on synthetic crossed deck families."""
from math import log
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import option_cross_results as study


def fixture():
    keys, rows = [], []
    for i in range(144):
        keys.append(((f'corp-{i//12}', f'runner-{i%12}'), i))
        for rival in ('medium', 'guarded', 'hard'):
            for fit in ('original', 'repeat'):
                for mode in ('hold', 'redraw'):
                    # Only one family reaches a second turn against Medium.
                    # Its effect reverses across fits. Hard always favors Hold.
                    crossed = rival == 'hard' or (rival == 'medium' and i < 12)
                    won = crossed and (mode == 'hold') != (rival == 'medium' and fit == 'repeat')
                    # z = +1/2 for Hold and -1/2 for Redraw on a changed path.
                    law = (dict(windows=2, crossed=1, next=2, tv=.5, kl=.125,
                                ratio=log(3) if mode == 'hold' else -log(3)) if crossed else
                           dict(windows=1, crossed=0, next=0, tv=0., kl=0., ratio=0.))
                    rows.append(dict(index=i, corp=rival, arm=fit+'-'+mode, steps=10,
                                     winner='runner' if won else 'corp', trace=mode if crossed else 'same',
                                     law=law))
    return keys, rows


class CrossResults(unittest.TestCase):
    def setUp(self):
        self.keys, self.rows = fixture()
        for module, name, value in [(study.support, 'GRID', study.support.digest(sorted(self.keys))),
                                    (study, 'DRAWS', 256)]:
            override = patch.object(module, name, value)
            override.start()
            self.addCleanup(override.stop)

    def test_pair_sum_and_registered_family_clusters(self):
        report = study.compare(self.keys, self.rows[::-1])
        hard = report['pooled']['hard']
        self.assertEqual(hard['pairs'], 288)
        self.assertEqual(hard['wins'], dict(hold=288, redraw=0))
        for name, expected in [('direct', 100), ('weighted', 50), ('weighted_minus_direct', -50), ('excess', 0)]:
            self.assertAlmostEqual(hard['effects'][name]['pp'], expected)
        self.assertAlmostEqual(hard['z']['rms'], .5)
        single = report['original']['medium']['effects']['direct']
        self.assertAlmostEqual(single['pp'], 100/12)
        self.assertEqual(single['leave_one_family_pp']['corp-0'], 0)
        self.assertGreater(single['crossed95_pp'][1], single['paired95_pp'][1])
        self.assertAlmostEqual(report['repeat']['transfer']['effects']['direct']['pp'], -100/24)
        pooled = report['pooled']['transfer']
        self.assertEqual((pooled['pairs'], pooled['added'], pooled['lost'], pooled['changed']), (576, 12, 12, 24))
        for key in ('paired95_pp', 'crossed95_pp'):
            self.assertEqual(pooled['effects']['direct'][key], [0., 0.])
        # Hold-only totals. TV is per second-turn main, KL is per game
        # including those without any second-turn decision.
        held = pooled['held']
        self.assertEqual((held['windows'], held['crossed'], held['next']), (600, 24, 48))
        self.assertEqual(held['tv_pct'], 25)
        self.assertAlmostEqual(held['nats_per_game'], 3/576)
        self.assertIsNone(report['pooled']['guarded']['held']['tv_pct'])

    def test_reject_unpaired_games_and_impossible_laws(self):
        first, second, *rest = self.rows
        for bad in (rest, [first, first, *rest], [dict(first, trace=second['trace']), second, *rest],
                    [dict(first, law=dict(first['law'], ratio=float('nan'))), second, *rest],
                    [dict(first, law=dict(first['law'], next=0)), second, *rest]):
            with self.assertRaises(ValueError):
                study.compare(self.keys, bad)


if __name__ == '__main__':
    unittest.main()
