"""Matched estimates for a changed initial move and its following opening."""
from itertools import product
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_recourse_score as study


def field(n):
    return [dict(index=i, grid=g, corp=r, schedule=study.schedule(i), switch=False, short_switch=False,
                 **{a: dict(winner='corp', kind='terminal', steps=150, roots=[{}]) for a in study.ARMS})
            for i, g, r in product(range(n), 'ab', study.FIELD)]


class Recourse(unittest.TestCase):
    def test_all_outcomes_and_forecast_directions_against_selected_games(self):
        # Enumerate both possible forecasts at each horizon and every
        # six-game win pattern. Compute forecast returns by choosing a game.
        cases = np.array(list(product((0, 1), repeat=8)))
        wins, switch, short = cases[:, :6], cases[:, 6], cases[:, 7]
        scores = study.effects(wins, switch, short)
        for j, (a0, b0, a1, b1, a2, b2, s, h) in enumerate(cases.tolist()):
            long0, long1, long2 = (a0,b0)[s], (a1,b1)[s], (a2,b2)[s]
            short0, short1 = (a0,b0)[h], (a1,b1)[h]
            expected = dict(
                interaction=(b1-b0)-(a1-a0), b1_minus_a1=b1-a1, b0_minus_a0=b0-a0,
                a1_minus_a0=a1-a0, b1_minus_b0=b1-b0, mean_replan=(a1+b1-a0-b0)/2,
                interaction_minus_coin=(b1-b2)-(a1-a2), mean_search_minus_coin=(a1+b1-a2-b2)/2,
                forecast1_minus_a1=long1-a1, forecast0_minus_a0=long0-a0,
                forecast2_minus_a2=long2-a2, forecast_interaction=(long1-long0)-(a1-a0),
                forecast_interaction_minus_coin=(long1-long2)-(a1-a2),
                depth0=long0-short0, depth1=long1-short1,
                depth_interaction=(long1-long0)-(short1-short0))
            self.assertEqual({k: v[j] for k, v in scores.items()}, expected)

    def test_count_caps_and_missing_openings_and_keep_effect_magnitudes(self):
        rows = field(2)
        for arm in study.ARMS:
            rows[0][arm]['roots'] = []
        rows[1]['a0']['winner'] = rows[1]['b1']['winner'] = 'runner'
        rows[1]['switch'] = True
        rows[5]['b0']['winner'] = 'runner'
        rows[5]['b1'].update(winner=None, kind='invalid', steps=3000)
        rows[5]['short_switch'] = True
        result = study.summarize(reversed(rows), n=2, draws=100)
        json.dumps(result, allow_nan=False)
        self.assertEqual(result['primary'], 'interaction')
        all_games = result['panels']['all']
        self.assertEqual((all_games['games'], all_games['switches'], all_games['short_switches']), (12,1,1))
        self.assertEqual(all_games['arms']['b1']['games_with_opportunity'], 11)
        self.assertEqual(all_games['arms']['b1']['caps'], 1)
        self.assertEqual(all_games['arms']['b1']['wins'], 1)
        changes = all_games['contrasts']
        x = changes['interaction']
        self.assertEqual((x['gained'], x['lost'], x['net'], x['net_by_grid']), (1,1,1,[2,-1]))
        self.assertAlmostEqual(x['pp'], 100/12)
        self.assertIsNone(x['crossed95_pp'])
        self.assertEqual(changes['mean_replan']['net'], -.5)
        self.assertEqual(changes['forecast_interaction']['net'], 2)
        self.assertEqual(changes['depth_interaction']['net'], 3)
        for k, net in [('a',2), ('b',-1), ('medium',0), ('guarded',2), ('hard',-1), ('transfer',2)]:
            self.assertEqual(result['panels'][k]['contrasts']['interaction']['net'], net)

    def test_registration_cancels_across_grids_and_rivals_in_each_draw(self):
        rows = field(16)
        for r in rows:
            r['b1' if r['grid'] == 'a' else 'b0']['winner'] = 'runner'
            if r['corp'] in ('medium','guarded'):
                r['switch'] = r['corp'] == 'medium'
                r['short_switch'] = not r['switch']
        panels = study.summarize(rows, n=16, draws=400)['panels']
        for group, key in [('all','interaction'), ('a','depth_interaction')]:
            x = panels[group]['contrasts'][key]
            self.assertGreater(x['gained'], 0)
            self.assertEqual(x['paired95_pp'], [0., 0.])
            self.assertIsNone(x['crossed95_pp'])

    def test_full_schedule_crosses_entire_families(self):
        rows = field(144)
        for row in rows:
            if row['schedule'][1].startswith('dev-runner-1-'):
                row['a0']['winner'] = row['b1']['winner'] = 'runner'
        stats = study.summarize(rows, draws=500)['panels']['all']['contrasts']['interaction']
        self.assertEqual(stats['net_by_grid'], [72,72])
        self.assertEqual(stats['crossed95_pp'][0], 0.)
        self.assertGreater(stats['paired95_pp'][0], 0.)
        self.assertGreater(stats['crossed95_pp'][1], stats['paired95_pp'][1])

    def test_reject_unpaired_games_bad_switches_and_false_caps(self):
        rows = field(1)
        for panel in [rows[:-1], rows[:-1]+rows[:1]]:
            with self.assertRaises(ValueError):
                study.summarize(panel, n=1)
        missing = dict(rows[0])
        missing.pop('b2')
        for bad in (missing, dict(rows[0], schedule=study.schedule(1)), dict(rows[0], switch=1),
                    dict(rows[0], short_switch=None), dict(rows[0], index=False),
                    dict(rows[0], a0=dict(rows[0]['a0'], roots=[])),
                    dict(rows[0], b0=dict(rows[0]['b0'], winner=None, kind='invalid'))):
            with self.assertRaises(ValueError):
                study.summarize([bad, *rows[1:]], n=1)
        for a in study.ARMS:
            rows[0][a]['roots'] = []
        for flags in ({'switch': True}, {'short_switch': True},
                      {'a1': dict(rows[0]['a1'], winner='runner')}):
            with self.assertRaises(ValueError):
                study.summarize([dict(rows[0], **flags), *rows[1:]], n=1)


if __name__ == '__main__':
    unittest.main()
