"""Audited continuations keep the original Runner clock, opening and bootstrap boundary."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from fork_followthrough import split
from fork_surrogate import Fork
from learning import Sequence


def row(t,n=2,s=1):
    x = np.zeros(52+33+36*n,np.int16)
    x[:3] = 1,n,0
    x[4:8] = s,s,t,2
    x[18] = 3
    return x


def frame(t,a,n=2,s=1):
    r = row(t,n,s)
    r[2] = -1
    return r,a,(-.5,.2,np.zeros(2))


def example():
    seq = Sequence([row(1),row(2),row(2,1),row(3),row(4,1),row(4)],1,
                   [(-.75,i/10,np.ones(2)) for i in range(6)])
    pair = Fork(0,1,.6,(-.75,-.6))
    frames = [frame(2,0,s=0),frame(2,0,n=1),frame(2,1),frame(3,0),frame(4,None)]
    cut = dict(root=1,move=1,end='bootstrap',choices=[0,1,0,0,1,0])
    return seq,1,pair,.5,.2,frames,cut


class History(unittest.TestCase):
    def test_separate_actions_and_memory_skip_forced_and_bootstrap(self):
        data = example()
        live,other = split(*data)
        self.assertEqual(list(live.targets()),[(3,.2)])
        self.assertEqual(list(other.targets()),[(3,0.),(4,0.)])
        self.assertEqual([int(r[2]) for r in other.rows],[0,1,0,1,0])
        self.assertEqual(live.rows[1][2],0)
        self.assertIsNot(live.rows[1],other.rows[1])
        self.assertEqual(other.behavior[1][0],-.6)
        self.assertEqual(other.behavior[2][2].tolist(),[0,0])
        self.assertEqual([int(r[2]) for r,_,_ in data[5]],[-1]*5)
        self.assertEqual(len(data[0].rows),6)

    def test_immediate_terminal_does_not_impute_a_followup(self):
        seq,k,pair,end,*_ = example()
        cut = dict(root=1,move=1,end='corp',choices=[0,1])
        _,other = split(seq,k,pair,end,-1.,[],cut)
        self.assertEqual(list(other.targets()),[])
        with self.assertRaisesRegex(ValueError,'terminal'):
            split(seq,k,pair,end,1.,[],cut)

    def test_reject_corrupt_record_or_leaked_horizon(self):
        for what in ('reply','clock','bootstrap','missing'):
            data = example()
            frames = data[5]
            if what == 'reply':
                data[6]['choices'][-1] = 1
            elif what == 'clock':
                frames[3][0][6] = 4
            elif what == 'bootstrap':
                frames[-1][0][6] = 3
            else:
                frames.pop()
            with self.assertRaises(ValueError):
                list(split(*data)[1].targets())
