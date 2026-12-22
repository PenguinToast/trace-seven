"""Coverage, crediting and cluster tests for repeated turn planning."""
from itertools import product
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_course_score as study


def field(n):
    def result(arm):
        return dict(winner='corp', kind='terminal', steps=180, roots=[
            dict(moves=[4, 2], chosen=4, values=[.1, .1] if arm in study.SEARCH else None)])
    return [dict(index=i, grid=g, corp=o, schedule=study.schedule(i), **{a: result(a) for a in study.ARMS})
            for i, g, o in product(range(n), 'ab', study.FIELD)]


class CourseScore(unittest.TestCase):
    def test_all_games_include_caps_and_nonparticipants(self):
        rows = field(3)
        for a in study.ARMS:
            rows[0][a]['roots'] = []
        rows[1]['turn'].update(winner='runner', roots=[
            dict(moves=[1, 6], chosen=6, values=[0., .25]),
            dict(moves=[2, 5], chosen=2, values=None),
            dict(moves=[4, 3], chosen=3, values=[-.8, -.2])])
        rows[5]['next']['winner'] = 'runner'
        rows[5]['turn'].update(kind='invalid', steps=3000, winner=None)
        rows[8]['turn']['winner'] = 'runner'
        result = study.summarize(reversed(rows), n=3, draws=200)
        json.dumps(result, allow_nan=False)
        all_games = result['panels']['all']
        self.assertEqual(all_games['games'], 18)
        arm = all_games['arms']['turn']
        self.assertEqual((arm['wins'], arm['caps'], arm['opportunities'], arm['games_with_opportunity']),
                         (2, 1, 19, 17))
        self.assertEqual((arm['changed_clicks'], arm['changed_games'], arm['missing_searches'],
                          arm['games_with_missing_search'], arm['ties']), (2, 1, 1, 1, 16))
        self.assertEqual(all_games['arms']['sample']['missing_searches'], 0)
        primary = result['primary']
        self.assertEqual(primary, 'turn_minus_next')
        delta = all_games['contrasts'][primary]
        self.assertEqual((delta['gained'], delta['lost'], delta['net'], delta['net_by_grid']), (2, 1, 1, [2, -1]))
        self.assertAlmostEqual(delta['pp'], 100/18)
        self.assertIsNone(delta['crossed95_pp'])
        self.assertEqual(len(all_games['contrasts']), 14)
        for group, net in [('transfer', 1), ('hard', 0), ('medium', 0), ('guarded', 1), ('a', 2), ('b', -1)]:
            self.assertEqual(result['panels'][group]['contrasts'][primary]['net'], net)

    def test_cluster_same_registration_across_policies_and_opponents(self):
        rows = field(16)
        for r in rows:
            if r['grid'] == 'a':
                r['turn']['winner'] = 'runner'
            else:
                r['next']['winner'] = 'runner'
            if r['corp'] == 'medium':
                r['two']['winner'] = 'runner'
            elif r['corp'] == 'guarded':
                r['sample']['winner'] = 'runner'
        all_games = study.summarize(rows, n=16, draws=500)['panels']['all']
        for key in ('turn_minus_next', 'two_minus_sample'):
            self.assertEqual(all_games['contrasts'][key]['paired95_pp'], [0., 0.])
            self.assertGreater(all_games['contrasts'][key]['gained'], 0)

    def test_crossed_uses_entire_families_on_complete_schedule(self):
        rows = field(144)
        for r in rows:
            if r['schedule'][1].startswith('dev-runner-1-'):
                r['turn']['winner'] = 'runner'
        report = study.summarize(rows, draws=500)
        delta = report['panels']['all']['contrasts'][report['primary']]
        self.assertEqual((delta['gained'], delta['net_by_grid']), (72, [36, 36]))
        # Every draw of Runner family one delivers one whole twelfth of the games.
        self.assertEqual(delta['crossed95_pp'][0], 0.)
        self.assertGreater(delta['paired95_pp'][0], 0.)
        self.assertGreater(delta['crossed95_pp'][1], delta['paired95_pp'][1])
        self.assertAlmostEqual(delta['crossed95_pp'][1] * 12 / 100,
                               round(delta['crossed95_pp'][1] * 12 / 100))

    def test_reject_incomplete_or_duplicated_schedule(self):
        rows = field(2)
        for data in (rows[:-1], rows[:-1]+rows[:1],
                     [dict(rows[0], schedule=study.schedule(1)), *rows[1:]],
                     [dict(rows[0], index=False), *rows[1:]]):
            with self.assertRaises(ValueError):
                study.summarize(data, n=2, draws=10)

    def test_reject_wrong_tie_break_missing_forecast_and_false_cap(self):
        for value in (None, [.5, .5], [1., .9], [0., np.nan]):
            rows = field(1)
            rows[0]['two']['roots'][0].update(chosen=2, values=value)
            with self.assertRaises(ValueError):
                study.summarize(rows, n=1, draws=10)
        rows[0]['two'].update(kind='invalid', winner=None, steps=203, roots=[])
        with self.assertRaises(ValueError):
            study.summarize(rows, n=1, draws=10)


class DifferentDraw(unittest.TestCase):
    def test_reversal_can_look_good_and_fail_on_the_second_draw(self):
        x = dict(earlier={'next': [[0, 0], [-.5, -.5]]}, paths=[[0, 0], [1, -.5]])
        self.assertEqual(study.repeatability(x, 'next', 'two'), (2, 0, 1, 0, 1, 0, .5, -.25))
        y = dict(earlier=x['earlier'], paths=[[0, 0], [-.5, 1]])
        self.assertEqual(study.repeatability(x, 'next', 'two'), study.repeatability(y, 'next', 'two'))

    def test_reverse_switch_and_incomplete_pair(self):
        x = dict(earlier={'next': [[0, 0], [1, 1]]}, paths=[[0, 0], [-.5, -1]])
        self.assertEqual(study.repeatability(x, 'next', 'two'), (2, 0, 2, 2, 0, 0, .75, .75))
        missing = dict(earlier=x['earlier'], paths=[[0, 0], [None, -1]])
        rows = [dict(index=0, two=dict(roots=[x, missing]))]
        result = study.reliability(rows, np.ones((4, 1)), 'next', 'two')
        self.assertEqual((result['unavailable'], result['supported']), (2, 2))
        self.assertEqual(result['other_draw95_pp'], [18.75, 18.75])


if __name__ == '__main__':
    unittest.main()
