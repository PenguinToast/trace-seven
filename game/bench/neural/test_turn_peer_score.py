"""Matched opening and follow-through effects for two Runner policies."""
from itertools import product
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_peer_score as study


def field(n):
    return [dict(index=i, grid=g, corp=r, schedule=study.schedule(i), root={},
                 **{a: dict(winner='corp', kind='terminal', steps=150) for a in study.ARMS})
            for i, g, r in product(range(n), 'ab', study.FIELD)]


class PeerScore(unittest.TestCase):
    def test_every_pattern_of_wins_separates_interactions_from_absolute_gains(self):
        cases = np.array(list(product((0, 1), repeat=6)))
        self.assertEqual(study.ARMS, ('a0', 'b0', 'c0', 'a1', 'b1', 'c1'))
        effects = study.effects(cases)
        pairs = ('c1 a0', 'c0 a0', 'c1 a1', 'b0 a0', 'b1 a1', 'c0 b0', 'c1 b1',
                 'a1 a0', 'b1 b0', 'c1 c0')
        for i, row in enumerate(cases.tolist()):
            won = dict(zip(study.ARMS, row, strict=True))
            expected = {k.replace(' ', '_minus_'): won[k[:2]]-won[k[-2:]] for k in pairs}
            follow = {a: won[a+'1']-won[a+'0'] for a in 'abc'}
            expected.update(interaction=follow['c']-follow['a'], interaction_vs_b=follow['c']-follow['b'])
            self.assertEqual({key: values[i] for key, values in effects.items()}, expected)

    def test_keep_untriggered_and_capped_games_in_each_denominator(self):
        rows = field(2)
        rows[0]['root'] = None
        for arm in study.ARMS:
            rows[0][arm]['winner'] = 'runner'
        rows[1]['a0']['winner'] = rows[1]['c1']['winner'] = 'runner'
        rows[5]['c0']['winner'] = 'runner'
        rows[5]['c1'].update(kind='invalid', winner=None, steps=3000)
        result = study.summarize(reversed(rows), n=2, draws=100)
        json.dumps(result, allow_nan=False)
        self.assertEqual(result['primary'], 'interaction')
        panels = result['panels']
        overall = panels['all']
        self.assertEqual(overall['games'], 12)
        self.assertEqual(overall['arms']['c1'], dict(
            games_with_opportunity=11, wins=2, win_pct=200/12, caps=1, steps=11*150+3000))
        x = overall['contrasts']['interaction']
        self.assertEqual((x['gained'], x['lost'], x['net'], x['net_by_grid']), (1, 1, 1, [2, -1]))
        self.assertAlmostEqual(x['pp'], 100/12)
        self.assertIsNone(x['crossed95_pp'])
        self.assertEqual(overall['contrasts']['c1_minus_a0']['net'], 0)
        for k, net in [('a', 2), ('b', -1), ('medium', 0), ('guarded', 2), ('hard', -1), ('transfer', 2)]:
            self.assertEqual(panels[k]['contrasts']['interaction']['net'], net)

    def test_resample_whole_registrations_and_crossed_families(self):
        rows = field(144)
        for row in rows:
            if row['schedule'][1].startswith('dev-runner-1-'):
                row['c1' if row['grid'] == 'a' else 'c0']['winner'] = 'runner'
        panels = study.summarize(rows, draws=500)['panels']
        x = panels['all']['contrasts']['interaction']
        self.assertEqual(x['net_by_grid'], [36, -36])
        self.assertEqual(x['paired95_pp'], [0., 0.])
        self.assertEqual(x['crossed95_pp'], [0., 0.])
        y = panels['a']['contrasts']['interaction']
        self.assertGreater(y['paired95_pp'][0], 0.)
        self.assertEqual(y['crossed95_pp'][0], 0.)
        self.assertGreater(y['crossed95_pp'][1], y['paired95_pp'][1])

    def test_reject_bad_pairs_false_caps_and_divergence_without_an_opening(self):
        rows = field(1)
        for panel in (rows[:-1], rows[:-1]+rows[:1]):
            with self.assertRaises(ValueError):
                study.summarize(panel, n=1)
        first = rows[0]
        for key in ('c1', 'root'):
            missing = dict(first)
            missing.pop(key)
            with self.assertRaises(ValueError):
                study.summarize([missing, *rows[1:]], n=1)
        for bad in (dict(first, index=False), dict(first, schedule=study.schedule(1)),
                    dict(first, root=[]), dict(first, a1=dict(first['a1'], winner=None, kind='invalid')),
                    dict(first, root=None, c0=dict(first['c0'], winner='runner')),
                    dict(first, root=None, c1=dict(first['c1'], steps=100))):
            with self.assertRaises(ValueError):
                study.summarize([bad, *rows[1:]], n=1)


if __name__ == '__main__':
    unittest.main()
