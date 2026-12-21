"""CPU-only checks for the paired exposure gradient and held-out estimates."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exposure_transfer as probe


def seq(seat, options):
    rows = [[0, n, n-1, 0, seat] for n in options]
    return SimpleNamespace(rows=rows, result=1, behavior=[(0., .2)]*len(rows), advantages=[.4]*len(rows))


class ExposureTests(unittest.TestCase):
    def test_only_live_runner_choices_count(self):
        corp, a, b = seq(0, [2, 1]), seq(1, [1, 3]), seq(1, [2, 2, 1])
        batch = [(s, 0) for s in [corp, a, b]]
        values, info = probe.factors([batch], {id(a): 2., id(b): .5})
        np.testing.assert_array_equal(values, [[1., 2., .5]])
        self.assertEqual((info['runner'], info['corp']), (3, 1))
        self.assertAlmostEqual(info['ess_fraction'], 2/3)
        rows, moves, target, ids = probe.targets(batch)
        self.assertEqual(rows.tolist(), [0, 17, 32, 33])
        self.assertEqual(moves.tolist(), [1, 2, 1, 1])
        self.assertEqual(ids, [id(corp), id(a), id(b), id(b)])
        np.testing.assert_allclose(target.numpy(), [[.4, .8]]*4)
        with self.assertRaises(ValueError):
            probe.factors([batch], {id(a): 1.})
        with self.assertRaises(ValueError):
            probe.factors([batch], {id(a): 1., id(b): 1., id(corp): .5})

    def test_hook_matches_explicit_weighted_objective(self):
        state = torch.tensor([[0]]*16+[[1]]*32)
        w = torch.tensor([1., 2., .6])
        def gradient(hook):
            x = torch.linspace(-.7, .9, 48, requires_grad=True)
            logits = torch.stack([x, -x], 1)
            value, effect = torch.tanh(x), x*x
            if hook:
                probe.weight_actor(w)(None, (state,), (logits, value, None, None, effect))
            logp = logits.log_softmax(1)
            diff = logp[:, 0]+.75
            entropy = -(logp.exp()*logp).sum(1)
            actor = -torch.minimum(diff.exp(), diff.exp().clamp(.8, 1.2))-.003*entropy
            actor += .2*(diff.expm1()-diff)
            if not hook:
                actor = w.repeat_interleave(16)*actor
            (actor.mean()+.25*value.square().mean()+.2*effect.mean()).backward()
            return x.grad
        torch.testing.assert_close(gradient(True), gradient(False), atol=1e-8, rtol=1e-6)

    def test_score_uses_old_distribution_and_ignores_padding(self):
        p = torch.tensor([[.4, .6, 0.], [1., 0., 0.]], dtype=torch.float64)
        q = torch.tensor([[.5, .5, 0.], [1., 0., 0.]], dtype=torch.float64)
        values = probe.score(p.log(), q.log(), torch.tensor([0, 0]), torch.tensor([[.4, -2.], [1., 1.]]))
        expected = .4*np.log(.8)+.6*np.log(1.2)
        np.testing.assert_allclose(values, [[.1, -.5, expected], [0., 0., 0.]])
        with self.assertRaises(ValueError):
            probe.score(p.log(), q.roll(1, 1).log(), torch.tensor([0, 0]), torch.ones((2, 2)))


if __name__ == '__main__':
    unittest.main()
