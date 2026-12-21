"""Tests for crossing each seat separately and selecting a legal contingent policy."""
from types import SimpleNamespace
import unittest

import torch

from turn_script import Script, Split
from turn_script_score import choose, panel, score, stability


ROOT = dict(moves=[4,2])


def setup(role):
    cfg = dict(seed='s',role=role,replica=3,jobs=[dict(index=1,turn=3,corp='guarded')])
    model = SimpleNamespace(width=3)
    worker = Split(model,cfg,True) if role in ('runner','corp') else Script(model,cfg)
    worker.roots[0] = ROOT
    worker.states[0,'live',-1,-1,'runner'] = torch.ones(3)
    return worker


def synthetic(worker, side, world=0):
    frame = dict(i=0,branch='sample',world=world,candidate=4,side=side)
    return [worker.streams[worker.source(frame)].random() for _ in range(3)]


def outcome(a,b):
    return dict(actual={str(move):dict(kind='terminal',winner='runner' if won else 'corp')
                        for move,won in zip(ROOT['moves'],(a,b))},later_main={'4':1,'2':4})


class ScriptTest(unittest.TestCase):
    def test_only_one_seat_swaps_and_real_runner_reuses_that_policy(self):
        for seat in ('runner','corp'):
            orig = setup('corp' if seat=='runner' else 'runner')
            self.assertEqual(synthetic(orig,seat),synthetic(setup(seat),seat,1))
        def draws(name,action):
            game = setup(name)
            def draw(turn,main):
                key = game.source(dict(i=0,branch='actual',world=-1,candidate=action,
                                       side='runner',turn=turn,main=main,count=2))
                self.assertTrue(torch.equal(game.states[key],torch.ones(3)))
                return game.streams[key].random()
            prefix = [draw(3,True),draw(4,True),draw(5,False)]
            self.assertEqual(game.followed[0,action],2)
            tail = [draw(5,True),draw(5,True)]
            self.assertEqual(game.followed[0,action],2)
            return prefix,tail
        p0,t0 = draws('zero',4)
        p1,t1 = draws('one',2)
        self.assertNotEqual(p0,p1)
        self.assertEqual(p0,synthetic(setup('corp'),'runner',0))
        self.assertEqual(p1,synthetic(setup('runner'),'runner',0))
        self.assertEqual(t0,t1)
        self.assertNotEqual(t0[0],t0[1])
        with self.assertRaisesRegex(ValueError,'Private'):
            setup('one').source(dict(i=0,branch='actual',world=-1,candidate=2,side='corp'))

    def test_joint_can_trade_a_safe_root_for_a_better_policy(self):
        # Independent opponent effects cancel only if each Runner plan sees both.
        def cell(a,w,r,c):
            v = (.4 if a==4 else .7*(2*r-1)) + .1*(2*c-1)
            return dict(end=dict(branch='sample',candidate=a,world=w,kind='horizon'),two=dict(value=v))
        sets = [[cell(a,w,w^x,w^y) for a in (2,4) for w in (1,0)]
                for x,y in ((0,0),(1,1),(1,0),(0,1))]
        pick = choose(ROOT,sets)
        self.assertEqual((pick['joint'],pick['stream'],pick['first']),(1,1,0))
        self.assertAlmostEqual(pick['values'][1][1],.7)
        sets[0][1]['end']['kind']='invalid'
        self.assertIsNone(choose(ROOT,sets))
        sets[0].pop()
        with self.assertRaisesRegex(ValueError,'Missing'):
            choose(ROOT,sets)

    def test_lucky_corp_draw_does_not_generalize(self):
        x = {(i,r,w,c): 1. if r==c else -1.
             for i in range(2) for r in range(2) for w in range(2) for c in range(2)}
        results = stability(x)
        for k in ('same','new_world'):
            self.assertEqual(list(results[k]),[.5,.5,0.])
        for k in ('new_corp','both'):
            self.assertEqual(list(results[k]),[-.5,-.5,0.])

    def test_ties_terminal_and_exact_control_averages(self):
        paths = [dict(end=dict(kind='terminal',branch='sample',candidate=a,world=w,winner='runner'))
                 for w in range(2) for a in (2,4)]
        pick = choose(ROOT,[paths]*4)
        self.assertEqual((pick['joint'],pick['stream'],pick['first']),(0,0,0))
        outcomes = [outcome(True,False),outcome(False,True)]
        arms = score(ROOT,pick,outcomes)
        self.assertEqual([arms[a]['win'] for a in ('joint','first','same','sample')],[1,.5,.5,.5])
        miss = score(ROOT,None,outcomes)
        self.assertTrue(all(v['win']==.5 for v in miss.values()))
        live = dict(actual={'-1':dict(kind='terminal',winner='corp')},later_main={'-1':0})
        no = score(None,None,[live,live])
        rows = [dict(index=i,root=p is not None,choice=p,scores=s) for i in range(144)
                for p,s in [(pick,arms),(None,no)]]
        result=panel(rows)
        self.assertEqual(result['effects']['joint_vs_first']['interval95'],[25.,25.])
        self.assertEqual((result['games'],result['roots']),(288,144))

    def test_joint_gain_can_hide_a_worse_opening(self):
        pick = dict(joint=1,stream=1,first=0,values=[[.3,.3],[-.8,.8]])
        outcomes = [outcome(True,False),outcome(True,True)]
        values = score(ROOT,pick,outcomes)
        rows = [dict(index=i,root=True,choice=pick,scores=values) for i in range(144)]
        effects = panel(rows)['effects']
        self.assertEqual(effects['joint_vs_first']['points'],0.)
        self.assertEqual(effects['joint_vs_same']['points'],50.)
        self.assertEqual(effects['same_vs_first']['points'],-50.)
