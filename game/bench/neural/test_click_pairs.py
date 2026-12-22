"""Checks for E1252 against the real mixed-batch CPU PPO update."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import click_pairs as clicks
import learning
from seat_transfer import measure


def seat(widths, side=1):
    rows = []
    for i, n in enumerate(widths):
        r = np.zeros(52+20+24*n+1, np.int16)
        r[:8] = 1, n, i%n, 0, side, side, 1, 2
        r[18] = 3
        r[73:72+24*n:24] = 1
        rows.append(r)
    return learning.Sequence(rows, 1, [(-.6, 0., np.zeros(2, np.float32))]*len(rows),
                             np.zeros(len(rows), np.float32),
                             np.linspace(.5, -.6, len(rows), dtype=np.float32))


class Net(torch.nn.Module):
    effects, device, spec = None, torch.device('cpu'), None

    def __init__(self):
        super().__init__()
        self.scores = torch.nn.Parameter(torch.tensor([[.04, .23, -.36]]*48))

    def forward(self, state, board, actions, **kwargs):
        z = self.scores.masked_fill(actions[:,:,1] == 0, -torch.inf)
        return z, z.new_zeros(len(state)), None, None


def sample(unchanged=False):
    runner = seat([2,1,3,2,2,3,2])
    runner.rows[2][8] = 1  # A reaction window.
    for row in runner.rows[5:]:
        row[6] = 2
    blocks = [(runner,0), (seat([3,3,2]),1), (seat([3,2,1],0),0)]
    net = Net()
    shifted = {0:1.13, 3:.92, 4:1.55, 5:.4, 6:1.08, 16:1.03, 17:.94}
    with torch.no_grad():
        for k,(seq, start) in enumerate(blocks):
            for i, row in enumerate(seq.rows[start:]):
                z = net.scores[k*16+i, :row[1]]
                lp = z.log_softmax(0)[row[2]]
                delta = 1. if unchanged else shifted.get(k*16+i, 1.)
                seq.behavior[start+i] = (float(lp-np.log(delta)), 0., np.zeros(2,np.float32))
    return net, blocks


class ClickPairs(unittest.TestCase):
    def test_pair_boundaries(self):
        _, blocks = sample()
        self.assertEqual(clicks.pairs(blocks), [(0,3),(3,4),(5,6),(16,17)])
        runner = seat([2]*7)
        self.assertEqual(clicks.pairs([(runner,3),(runner,6),(runner,0)],3),
                         [(0,1),(1,2),(6,7),(7,8)])

    def test_negative_control_deranges_endpoints(self):
        for edges in ([(0,2),(2,5),(5,7)], [(0,2),(3,8)], clicks.pairs(sample()[1])):
            for seed in range(8):
                result = clicks.shuffle(edges, seed)
                self.assertEqual(clicks.shuffle(edges, seed), result)
                self.assertTrue(set(edges).isdisjoint(result))
                self.assertTrue(all(i != j for i,j in result))
                for axis in (0,1):
                    self.assertCountEqual([p[axis] for p in result], [p[axis] for p in edges])
        self.assertEqual(clicks.shuffle([], 42), [])
        for impossible in ([(1,2)], [(1,2),(2,3)]):
            with self.assertRaisesRegex(ValueError, 'derangement'):
                clicks.shuffle(impossible, 42)

    def test_exact_loss_derivative_and_unchanged_forward(self):
        net, blocks = sample()
        opt = torch.optim.AdamW(net.parameters())
        ordinary = measure(net, opt, blocks, learning)
        original = net.scores.grad.clone()
        ordered = clicks.pairs(blocks)
        for edges in (ordered, clicks.shuffle(ordered, 92)):
            d, a = {}, {}
            for k,(seq,start) in enumerate(blocks):
                for t,r in enumerate(seq.rows[start:]):
                    i = k*16+t
                    old = seq.behavior[start+t][0]
                    lp = net.scores[i,:r[1]].log_softmax(0)[r[2]]
                    d[i] = (lp-old).exp().clamp(.8,1.2)-1.
                    a[i] = float(seq.advantages[start+t])
            # Six Runner choices, two on the next Runner, two Corp.
            loss = -sum(d[i]*d[j]*a[j] for i,j in edges)/10
            expected, = torch.autograd.grad(loss, net.scores)
            self.assertGreater(float(expected.norm()), 0.)
            stats = {}
            totals = measure(net, opt, blocks, learning, clicks.hook(blocks, edges, stats))
            self.assertTrue(torch.equal(ordinary, totals))
            torch.testing.assert_close(net.scores.grad, original+expected, rtol=2e-6, atol=2e-8)
            self.assertEqual((stats['pairs'],stats['choices']), (4,10))
            self.assertAlmostEqual(stats['correction_norm'], float(expected.norm()), places=7)
            self.assertAlmostEqual(stats['original_norm'], float(original.norm()), places=7)
            self.assertAlmostEqual(stats['dot'], float((original*expected).sum()), places=8)
            self.assertTrue(torch.equal(net.scores.grad[18:], original[18:]))

    def test_behavior_and_empty_edges(self):
        net, blocks = sample(unchanged=True)
        opt = torch.optim.AdamW(net.parameters())
        measure(net, opt, blocks, learning)
        original = net.scores.grad.clone()
        for edges in ([], clicks.pairs(blocks)):
            stats = {}
            measure(net, opt, blocks, learning, clicks.hook(blocks, edges, stats))
            self.assertTrue(torch.equal(net.scores.grad, original))
            self.assertEqual(stats['correction_norm'], 0.)

    def test_malformed_edges(self):
        _, blocks = sample()
        for edges in ([(3,3)], [(1,3)], [(0,9)], [(0,32)], [(0,3),(0,6)]):
            with self.assertRaises(ValueError):
                clicks.hook(blocks, edges, {})


if __name__ == '__main__':
    unittest.main()
