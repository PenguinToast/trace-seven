"""E1259. Equivalent forward memory, selective gradients and paired receipts."""
from copy import deepcopy
from types import SimpleNamespace
import unittest

import numpy as np
import torch

import stitch_gate as gate
import stitch_memory as memory


def fixture(device,slot,i,log):
    n = log[-1]['shared']['blocks']
    enabled = gate.assignment(device,slot)
    k = (n+63)//64
    stats = dict(bundles=n-2,runner=n-3,corp=3,short=2,round=5,joins=2,
                 cuts=5 if enabled else 2,batches=k,calls=k)
    return dict(device=device,slot=slot,iteration=i,enabled=enabled,blocks=n,population='9'*64,
                rollout_sha256=log[-4]['rollout_sha256'],behavior_sha256=log[-4]['behavior_sha256'],
                passes=[dict(stats,order=p*64) for p in '12'])


class Stitch(unittest.TestCase):
    def test_grouping_does_not_mix_histories_or_split_a_bundle(self):
        for runner in ((1,), (33,), (17,), (48,48,1,1),(5,97,22,3,152,99),(1557,2,311,312,63,16,17)):
            seqs = []
            cache = SimpleNamespace(length=16,sequences=seqs,index={},shapes=[],device='cpu')
            for length in runner:
                for side,n in ((0,1),(1,length)):
                    s = SimpleNamespace(rows=[[1,1,0,0,side,0,1+i//19] for i in range(n)])
                    seqs.append(s)
                    for i in range(0,n,16):
                        cache.index[id(s),i] = len(cache.shapes)
                        cache.shapes.append((3+i%7,2+i%5,False,min(16,n-i)))
            layouts = [memory.Layout(cache,seqs,x) for x in (True,False)]
            for seed in (1,8):
                proofs = []
                for layout in layouts:
                    batches = layout.order(seqs,16,1024,np.random.default_rng(seed),True)
                    self.assertTrue(all(len(b)==64 for b in batches[:-1]))
                    seen = []
                    for batch in batches:
                        for j,(s,start) in enumerate(batch):
                            seen.append((id(s),start))
                            if s.rows[0][4]==1 and start%64:
                                self.assertNotEqual(j%4,0)
                                self.assertIs(batch[j-1][0],s)
                                self.assertEqual(batch[j-1][1],start-16)
                    self.assertCountEqual(seen,list(cache.index))
                    proofs.append(layout.stats(len(batches)))
                self.assertEqual(proofs[0]['order'],proofs[1]['order'])
                self.assertEqual(proofs[0]['cuts'],proofs[1]['round'])
                self.assertEqual(proofs[1]['cuts'],proofs[0]['joins'])

    def test_outputs_and_gradients_match_independent_seat_replay(self):
        with torch.random.fork_rng():
            torch.manual_seed(1259)
            gru = torch.nn.GRU(8,8,batch_first=True)
            # Four Runner blocks, a partial Runner window, then one Corp block.
            g = 7
            joins = torch.tensor([False,True,True,True,False,True,False])
            state = torch.zeros(g*16,48,dtype=torch.int16)
            state[:96,0] = 1
            state[:64,2] = torch.arange(64)//19
            state[64:96,2] = torch.arange(32)//16
            state[96:,2] = torch.arange(16)
            x = torch.randn(g,16,8,requires_grad=True)
            h = torch.randn(1,g,8)
            weights = torch.randn_like(x)
            outputs = []
            for on in (False,True):
                cut = memory.masks(state,joins,on)
                self.assertEqual(torch.nonzero(cut.flatten()).flatten().tolist(),
                                 [19,38,57,80] if on else [16,32,48,80])
                actual,final = memory.recurrent(gru,x,h,cut,joins)
                ref = []
                for j in range(g):
                    if not joins[j]:
                        carried = h[:,j:j+1]
                    for t in range(16):
                        if cut[j,t]:
                            carried = carried.detach()
                        out,carried = gru(x[j:j+1,t:t+1],carried)
                        ref.append(out)
                expected = torch.cat(ref,1).view_as(x)
                torch.testing.assert_close(actual,expected,atol=1.e-6,rtol=1.e-5)
                torch.testing.assert_close(final[0],expected[:,-1])
                variables = (x,*gru.parameters())
                for a,b in zip(torch.autograd.grad(actual,variables,weights),
                               torch.autograd.grad(expected,variables,weights),strict=True):
                    torch.testing.assert_close(a,b,atol=1.e-5,rtol=1.e-4)
                outputs.append(actual)
            self.assertTrue(torch.equal(*outputs))

    def test_missing_or_duplicate_receipt_and_wrong_schedule(self):
        from test_shared_epoch import marker
        log = marker()
        log[-4].update(iteration=0,games=432,teacher_free=True,rollout_sha256='0'*64,behavior_sha256='4'*64)
        for slot in (0,1):
            good = fixture(0,slot,0,log)
            gate.verify(good,0,0,False,slot=slot,log=log)
            for key in ('calls','runner','short','joins','cuts','batches'):
                proof = deepcopy(good)
                proof['passes'][0][key] += 1
                with self.assertRaises(ValueError):
                    gate.verify(proof,0,0,False,slot=slot,log=log)
            for delta in (dict(population=''),dict(behavior_sha256='5'*64),
                          dict(passes=good['passes'][:1]),dict(slot=1-slot),dict(iteration=2)):
                with self.assertRaises(ValueError):
                    gate.verify(dict(good,**delta),0,0,False,slot=slot,log=log)
