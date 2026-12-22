"""Business checks for the memory diagnostic on interrupted Runner turns."""
import unittest

import numpy as np
import torch

from turn_gradient import spans, influence, describe, HORIZON


class Gradients(unittest.TestCase):
    def test_span_includes_every_prompt_and_excludes_gaps(self):
        rows = np.zeros((11,52),dtype=int)
        rows[:,1] = 1
        rows[:,4:6] = 1
        rows[:,6] = [1]*3+[2]*5+[4]*3
        rows[:,7] = 2
        rows[:,18] = 1
        rows[[1,3,5,7,8,10],1] = 3
        rows[5,28] = 1
        self.assertEqual(spans(rows),[(7,3,1),(10,8,None)])

    def test_prefix_matches_full_autograd(self):
        with torch.random.fork_rng():
            torch.manual_seed(1255)
            gru = torch.nn.GRU(7,7,batch_first=True)
            x = torch.randn(2,11,7,requires_grad=True)
            y,_ = gru(x)
            seeds = torch.randn(2,11,2,7)
            traces = torch.stack([x.detach(),y.detach(),*seeds.unbind(2)],2)
            roots = [(0,10),(0,0),(1,4),(1,2)]
            energy,_ = influence(gru,traces,roots,limit=6)
            for i,(j,end) in enumerate(roots):
                for k in range(2):
                    dx, = torch.autograd.grad(y[j,end],x,seeds[j,end,k],retain_graph=True)
                    ref = dx[j,:end+1].double().square().sum(1).flip(0)[:6].numpy()
                    np.testing.assert_allclose(energy[i,k,:len(ref)],ref,rtol=2e-5,atol=1e-11)
                    self.assertFalse(energy[i,k,len(ref):].any())

    def test_cut_is_at_first_step_and_skips_direct_path(self):
        energy = np.zeros((2,2,HORIZON))
        energy[:,:,0] = 1000
        energy[:,:,1] = 2
        energy[1,:,2] = 4
        report = describe([(16,15,-1),(18,16,0)],energy)
        self.assertEqual(report['turn']['complete'],[1,2,2,2])
        self.assertEqual(report['two']['possible'],[0,1,1,1])
        for name in ('policy','value'):
            self.assertEqual(report[name]['cut16']['pooled'],.25)
            self.assertEqual(report[name]['before_first']['pooled'],0.)
