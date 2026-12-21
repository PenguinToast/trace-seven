import itertools
import unittest

import numpy as np
import torch

from plan_features import partition, main_menu
from plan_memory import Plan, features, tilt, conditional
from plan_fit import segments


class LatentPolicyTest(unittest.TestCase):
    def test_replayed_draw_edges_and_excluded_prompts(self):
        draw, p = partition(np.array([0.,0.,0.,0.,-1000.,0.]),np.array([2,2,2]),
                            np.array([0,(1<<23),(1<<24)-1]))
        np.testing.assert_array_equal(draw,[0,1,1])
        np.testing.assert_array_equal(p,[.5,.5,.5,.5,0,1])
        x = np.zeros((7,48),int)
        x[:,[0,1,2,3,14]] = [1,1,3,2,4]
        x[1,0]=x[2,1]=x[3,14]=0
        x[4,3]=x[5,4]=x[6,24]=1
        np.testing.assert_array_equal(main_menu(x),[True]+[False]*6)

    def test_stream_and_training_equal_exact_joint_mixture(self):
        p = torch.tensor([[.3,.7],[.6,.4],[.25,.75]],dtype=torch.float64)
        z = torch.tensor([[[0.,3.],[1.,1.]],[[2.,1.],[0.,0.]],[[1.,0.],[0.,1.]]],dtype=p.dtype)
        w = torch.tensor([.4,-.3],dtype=p.dtype,requires_grad=True)
        d = torch.vmap(tilt,in_dims=(0,0,None))(torch.vmap(features)(z,p),p,w)
        self.assertTrue((d.abs()<=.9).all())
        total = 0.
        for choices in itertools.product((0,1),repeat=3):
            actions = torch.tensor(choices)
            actual = conditional(d,actions,torch.zeros(3,dtype=torch.long),torch.arange(3))*p
            plan = Plan(2)
            for i,a in enumerate(choices):
                q = plan.propose([1,1,2][i],p[i],d[i].detach())
                torch.testing.assert_close(q,actual[i],rtol=1e-10,atol=1e-12)
                plan.commit(a)
            joint = actual[torch.arange(3),actions].prod()
            direct = sum((p*(1+s*d))[torch.arange(3),actions].prod()/2 for s in (-1,1))
            torch.testing.assert_close(joint,direct)
            torch.testing.assert_close(torch.autograd.grad(joint,w,retain_graph=True)[0],
                                       torch.autograd.grad(direct,w,retain_graph=True)[0])
            total += float(joint.detach())
        self.assertAlmostEqual(total,1.)

    def test_draw_discrepancy_affects_only_later_choices_before_reset(self):
        from plan_sensitivity import previous_mismatch
        chosen = np.array([0,0,1,0,0,0,1])
        logged = np.zeros_like(chosen)
        affected, counts = previous_mismatch(np.array([0,0,0,0,0,1,1]),
                                              np.array([1,1,1,2,3,1,1]),chosen,logged)
        self.assertEqual(affected.tolist(),[False,False,False,True,False,False,False])
        self.assertEqual(counts,dict(rows=7,mismatch=2,affected=1,windows=3,with_mismatch=2))

    def test_reject_changed_control_or_inconsistent_identical_trace(self):
        from plan_field import jobs,validate
        cfg = jobs('test',0)
        rows = [dict(**j,winner='runner',steps=50,trace='aa'*32,
                     tally=dict(first=2,later=3,reset=1 if j['arm']!='base' else 0))
                for j in cfg['jobs']]
        for r in rows:
            if r['arm']=='one':
                r['tally']['reset'] = 2
        self.assertEqual(validate(rows,cfg),5*len(rows))
        rows[1]['winner']='corp'
        with self.assertRaisesRegex(ValueError,'Conflicting'):
            validate(rows,cfg)
        rows[1]['winner']='runner'
        rows[0]['tally']['different']=1
        with self.assertRaisesRegex(ValueError,'control'):
            validate(rows,cfg)

    def test_no_lookahead_across_long_histories_and_reset(self):
        turn = np.array([1]*20+[2,3,3,1,1])
        game = np.array([0]*23+[1]*2)
        group,step = segments(game,turn)
        self.assertEqual(step.tolist(),list(range(21))+[0,1,0,1])
        self.assertEqual(segments(game,turn,1)[1][20],0)
        d = torch.tensor([[.3,-.3]]*25)
        choices = torch.zeros(25,dtype=torch.long)
        q = conditional(d,choices,group,step)
        self.assertTrue((q[[0,21,23]]==1).all())
        self.assertGreater(q[20,0],1.25)
        choices[16:] = 1
        new = conditional(d,choices,group,step)
        self.assertTrue(torch.equal(q[:17],new[:17]))
        self.assertFalse(torch.equal(q[17:],new[17:]))
        plan = Plan(2)
        p = torch.tensor([.5,.5])
        plan.propose(2,p,d[0])
        with self.assertRaises(ValueError):
            plan.propose(3,p,d[0])
        plan.commit(1)
        torch.testing.assert_close(plan.propose(3,p,d[0]),p)
        plan.commit(0)
        with self.assertRaises(ValueError):
            plan.propose(1,p,d[0])
