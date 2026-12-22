import unittest
from types import SimpleNamespace

import torch

from turn_fit import boundaries, recurrent, ARMS


class TurnCuts(unittest.TestCase):
    def test_runner_turn_cuts_without_changing_predictions_or_corp(self):
        batch = [(SimpleNamespace(rows=[[0]*4+[seat,0,t//20+1] for t in range(59)]),0)
                 for seat in (0,1)]
        with torch.random.fork_rng():
            torch.manual_seed(1257)
            net = torch.nn.GRU(5,5,batch_first=True)
            x = torch.randn(2,64,5,requires_grad=True)
            h = torch.zeros(1,2,5)
            control = net(x,h)[0]
            terms = []
            for arm in ARMS:
                cuts = boundaries(batch,arm)
                y,_ = recurrent(net,cuts,x,h)
                torch.testing.assert_close(y,control,atol=1e-6,rtol=1e-5)
                grad, = torch.autograd.grad(y[:,35].sum(),x)
                self.assertEqual(torch.nonzero(grad[0].abs().sum(1)).flatten().tolist(),list(range(32,36)))
                start = dict(short=32,round=20,long=0)[arm]
                self.assertEqual(torch.nonzero(grad[1].abs().sum(1)).flatten().tolist(),list(range(start,36)))
                terms.append((grad[0],y.detach()))
            for g,y in terms[1:]:
                self.assertTrue(torch.equal(terms[0][0],g) and torch.equal(terms[0][1],y))
