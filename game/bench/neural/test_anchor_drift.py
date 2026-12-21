"""Check voluntary KL directions and block-boundary memory alignment."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_drift as drift
import model
from test_anchor_memory import Policy, SPEC, PROFILE, sample


class ReplayGeometry(unittest.TestCase):
    def test_masked_kl_gradient_matches_autograd(self):
        old = torch.tensor([[.2, .8, 0.], [.15, .35, .5]], dtype=torch.float64)
        valid = old > 0
        gradient, menus = [], []
        for pattern in (old.flip(0), old.roll(1, 1)):
            x = pattern.clone().requires_grad_()
            logp = x.masked_fill(~valid, -torch.inf).log_softmax(1)
            loss = (logp.exp()[valid]*(logp[valid]-old[valid].log())).sum()
            gradient.append(torch.autograd.grad(loss, x)[0])
            menus.append(logp.detach())
        metrics = drift.stats(old.log(), *menus, valid)
        self.assertAlmostEqual(metrics['dot'], float((gradient[0]*gradient[1]).sum()), places=12)
        for key, grad in zip(('g2', 'h2'), gradient, strict=True):
            self.assertAlmostEqual(metrics[key], float(grad.square().sum()), places=12)

    def test_ragged_sequences_exclude_initial_and_padded_menus(self):
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(2937)
            old = Policy(dict(SPEC, profile=PROFILE), width=192, depth=3, mechanics=True).eval()
        tapes = [sample(turns=n, width=192)[0][0].rows for n in (17, 33, 39)]
        expected = sum(int(r[1] > 1) for seq in tapes for r in seq[16:])
        same = drift.measure(model, old, old, tapes)
        self.assertEqual(same['rows'], expected)
        self.assertTrue(all(v == 0 for k, v in same.items() if k != 'rows'))
        shifted = deepcopy(old)
        with torch.no_grad():
            shifted.history.bias_ih_l0[-192:].add_(.7)
        other = drift.measure(model, old, shifted, tapes)
        self.assertEqual(other['rows'], expected)
        self.assertGreater(other['stale_kl'], 0.)
        self.assertGreater(other['tv'], 0.)


if __name__ == '__main__':
    unittest.main()
