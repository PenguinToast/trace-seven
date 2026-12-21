import unittest
import numpy as np

from turn_shift import continues, pair, residual
from turn_shift_score import effects, validate


class ShiftTest(unittest.TestCase):
    def test_full_policy_change_integrates_over_omitted_moves(self):
        before = np.array([.55,.25,.15,.05])
        after = np.array([.40,.22,.2,.18])
        wins = np.array([.1,.9,.6,.2])
        t,a,b = residual(before,after)
        self.assertAlmostEqual(t,.18)
        self.assertEqual(a@b,0)
        self.assertAlmostEqual(t*(b@wins-a@wins),(after-before)@wins)
        for i in range(15):
            tv,(x,y) = pair(before,after,[i])
            self.assertEqual(tv,t)
            self.assertIn(x,[0,1])
            self.assertIn(y,[2,3])
        self.assertEqual(pair(before,before,[1])[0],0)
        with self.assertRaises(ValueError):
            residual(before,[0,0,0,0])

    def test_switch_back_at_the_round_boundary(self):
        for arm,n in [('parent',0),('one',1),('two',2)]:
            self.assertEqual([continues(arm,6,t) for t in (6,7,8)],[True]*n+[False]*(3-n))
        with self.assertRaises(ValueError):
            continues('one',6,5)

    def test_local_interaction_and_unreached_roots(self):
        score = effects(.25,[(1,0),(0,0),(0,1)])
        self.assertEqual(score['parent'],-25)
        self.assertEqual(score['two_parent'],50)
        self.assertEqual(score['two_one'],25)
        end = dict(steps=18,kind='terminal',winner='runner')
        arms = [dict(fork=None,ends=[end]) for _ in range(3)]
        ref = dict(root=None,live=end)
        v,n = validate('a',ref,0,arms)
        self.assertEqual(set(v.values()),{0})
        self.assertEqual(n['played'],3)
        arms[1]['ends'] = []
        with self.assertRaises(ValueError):
            validate('a',ref,0,arms)
