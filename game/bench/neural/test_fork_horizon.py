"""Whole trajectories, follow-through and the E1487 denominator."""
from collections import Counter
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parent))
import fork_horizon_score as score
from fork_horizon_score import trial


def row(winners,prefix='d'*64):
    job = dict(index=3,corp='hard',turn=6)
    p,q = [.75,.25],[.5,.5]
    tv,moves = trial.shift.pair(p,q,trial.key('test',job))
    f = dict(tv=tv,moves=moves,p=p,q=q,step=110)
    events = [dict(i=0,candidate=m,winner=w,steps=200,branch='actual',world=-1,kind='terminal')
              for m,w in zip(moves,winners,strict=True)]
    return dict(prefix=prefix,fork=f,ends=events)


class Horizon(unittest.TestCase):
    def test_normalize_both_directions_when_the_best_move_rounds_to_one(self):
        from fork_horizon_check import proposals
        label = 'fork-horizon-dev-e1487-b0'
        job = dict(index=12,corp='guarded',turn=6)
        p,q = [9.321012711671628e-11,1.0],[2.947714294876391e-11,1.0]
        tv,moves = trial.shift.pair(p,q,trial.key(label,job))
        self.assertGreater(tv,0)
        f = dict(tv=tv,moves=moves,p=p,q=q)
        self.assertEqual(proposals(label,job,f),[0,1])
        with self.assertRaisesRegex(ValueError,'residual sample'):
            proposals(label,job,dict(f,moves=[1,0]))
        with self.assertRaisesRegex(ValueError,'residual sample'):
            proposals(label,job,dict(f,tv=0))

    def test_balanced_schedule_all_anchors_both_grids(self):
        counts = Counter()
        seeds = {}
        for origin in trial.ORIGINS:
            for start in range(0,144,trial.WIDTH):
                block = trial.schedule(origin,start)
                seeds[origin] = block['seed']
                for job in block['jobs']:
                    counts[job['index'],job['corp'],job['turn']] += 1
        self.assertEqual(len(counts),144*3*2)
        self.assertEqual(set(counts.values()),{2})
        self.assertEqual(seeds['a0'],seeds['a1'])
        self.assertNotEqual(seeds['a0'],seeds['b0'])
        self.assertNotIn(trial.schedule('a0',0,True)['seed'],seeds.values())

    def test_opening_cannot_change_with_time_allowed(self):
        config = dict(jobs=[dict(index=3,corp='hard',turn=6)])
        data = {a:dict(rows=[row(['corp','runner'])],later=i)
                for i,a in enumerate(trial.shift.ARMS)}
        score.checked.validate('test',config,data)
        for k in ('prefix','fork','ends'):
            edited = deepcopy(data)
            case = edited['two']['rows'][0]
            if k=='prefix':
                case[k] = 'b'*64
            elif k=='fork':
                case[k]['moves'].reverse()
            else:
                case[k].reverse()
            with self.assertRaisesRegex(ValueError,'Changed opening|swapped'):
                score.checked.validate('test',config,edited)

    def test_compare_new_and_old_moves_then_difference_between_rounds(self):
        rows = [row(['corp','corp']),row(['runner','corp']),row(['corp','runner'])]
        v,c = score.measure(rows)
        self.assertEqual((v['parent'],v['one'],v['two'],v['two_one']),(0,-25,25,50))
        self.assertEqual(c['played'],6)
        rows[2]['ends'][1]['winner'] = None
        v,c = score.measure(rows)
        self.assertEqual((v['two_one'],c['cap_bound']),(25,25))

    def test_keep_games_without_an_opening_and_split_hard(self):
        missed = dict(fork=None,ends=[dict(winner='corp')])
        zero = score.measure([missed]*3)
        changed = score.measure([row(['corp','corp']),row(['corp','corp']),row(['corp','runner'])])
        data = {(origin,i,r):changed if i==7 and r!='hard' else zero
                for origin in trial.ORIGINS for i in range(144) for r in trial.FIELD}
        report = score.score(data)
        self.assertEqual(report['hard']['estimates']['two_one']['mean'],0)
        self.assertEqual(report['transfer']['counts']['roots'],8)
        main = report['transfer']['estimates']['two_one']
        self.assertAlmostEqual(main['mean'],25/144)
        self.assertEqual(main['interval95'][0],0)
        del data['a0',0,'hard']
        with self.assertRaisesRegex(ValueError,'Incomplete learner field'):
            score.score(data)
