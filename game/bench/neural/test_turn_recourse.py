"""E1287. A forecast must not choose the first click or change a missed follow-up."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_recourse as study
import turn_recourse_read as reader


def example(index=0, *, initial=True, again='ab', rival='medium'):
    row = dict(index=index, grid='a', turn=study.target('a', index), corp=rival)
    second = row['turn']+1
    bit = study.game.coin('turn-recourse-e1287-a', row, second)
    for arm in study.ARMS:
        roots = []
        searches = 0
        if initial:
            for i in range(1+int(arm[0] in again)):
                item = dict(round=i+1, turn=row['turn']+i, prefix='e'*64, clicks=3,
                            kinds=['play','run'], moves=[1,4], greedy=1, probability=[.5,.25])
                if study.planning(arm,i):
                    searches += 1
                    item['paths'] = [[-.1, .1],[.9,.3]]
                    if not i:
                        item['short'] = [[-.1,.1],[.9,-1.]]
                item['chosen'] = study.forced(arm,i,item,bit)
                roots.append(item)
        # Equal histories must reproduce complete outcomes whenever there is
        # no effective choice difference. Only b with an actual switch wins.
        history = [v['chosen'] for v in roots]
        row[arm] = dict(steps=73, kind='terminal', winner='runner' if history==[4,4] else 'corp',
                        digest=str(history), roots=roots, counts=dict(live=8,horizon=4*searches))
    row.update(switch=initial, short_switch=False)
    return row


class Recourse(unittest.TestCase):
    def test_no_deferral_into_a_later_round(self):
        self.assertIsNone(study.stage(2,3,[]))
        self.assertEqual(study.stage(3,3,[]),0)
        self.assertIsNone(study.stage(4,3,[]))
        self.assertIsNone(study.stage(5,3,[{'turn':3}]))
        self.assertEqual(study.stage(4,3,[{'turn':3}]),1)
        with self.assertRaises(ValueError):
            study.stage(4,3,[{'turn':2}])
        self.assertEqual([study.target(g,i) for g in 'ab' for i in (0,1)], [3,6,6,3])

    def test_forecast_does_not_choose_the_live_opening(self):
        row = example()
        study.check(row)
        self.assertEqual(study.switches(row), (True,False))
        self.assertEqual([row[a]['roots'][0]['chosen'] for a in study.ARMS], [1,4]*3)
        row['a0']['roots'][0]['chosen'] = 4
        with self.assertRaisesRegex(ValueError, 'intervention'):
            study.check(row)

    def test_fallback_on_missing_world_and_mismatched_pair(self):
        row = example()
        row['a0']['roots'][0]['paths'][0][1] = None
        self.assertEqual(study.switches(row), (False,False))
        with self.assertRaisesRegex(ValueError, 'Mislabeled'):
            study.check(row)
        row['switch'] = False
        study.check(row)
        row['b2']['roots'][1]['probability'][1] += 1e-7
        with self.assertRaisesRegex(ValueError, 'common policy'):
            study.check(row)

    def test_keep_asymmetric_and_missing_replan_opportunities(self):
        rows = [example(initial=False), *(example(again=choices) for choices in ('', 'a', 'b', 'ab'))]
        for row in rows:
            study.check(row)
        x = reader.breakdown(rows)['opportunities']
        self.assertEqual(set(x), {'no opening','a only','b only','both','neither'})
        self.assertEqual(sum(v['interaction'] for v in x.values()), 2)
        rows[1]['b1']['winner'] = 'runner'
        with self.assertRaisesRegex(ValueError, 'Divergence'):
            study.check(rows[1])

    def test_verify_jobs_and_reject_an_incomplete_search(self):
        schedule = study.config('a',0)
        rows = [example(k['index'],rival=k['corp']) for k in schedule['jobs'][::6]]
        data = dict(schedule=schedule, elapsed=100, rows=rows)
        self.assertEqual(reader.verify_batch(data,'a',0), 48*6*8)
        bad = deepcopy(data)
        bad['rows'].reverse()
        with self.assertRaisesRegex(ValueError, 'order'):
            reader.verify_batch(bad,'a',0)
        rows[0]['b1']['counts']['horizon'] -= 1
        with self.assertRaisesRegex(ValueError, 'Missing search'):
            reader.verify_batch(data,'a',0)


if __name__ == '__main__':
    unittest.main()
