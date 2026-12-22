"""Finite-action and exact clipped-gradient checks for the isolated paired objective."""
from random import Random
from types import SimpleNamespace
import unittest
from unittest.mock import Mock

import numpy as np
import torch

import fork_surrogate as paired


class ForkTest(unittest.TestCase):
    def test_keep_the_live_move_and_sample_only_its_complement(self):
        p = np.log(np.array([.25, .625, .125], np.float32))
        masses = paired.counts(p)
        rng = Mock()
        for draw, extra in [(0, 0), (int(masses[0])-1, 0), (int(masses[0]), 2),
                            (int(masses[0]+masses[2])-1, 2)]:
            rng.randrange.return_value = draw
            pair = paired.branch(p, 1, rng)
            rng.randrange.assert_called_with(int(masses[0]+masses[2]))
            self.assertEqual((pair.live, pair.extra, pair.mass), (1, extra, masses[1]/paired.DRAWS))
        rng.reset_mock()
        for i in (0, 2):
            pair = paired.branch(p, i, rng)
            self.assertEqual((pair.live, pair.extra, pair.mass), (i, 1, 1-masses[1]/paired.DRAWS))
        rng.randrange.assert_not_called()
        sharp = np.array([0., -80.], np.float32)
        self.assertIsNone(paired.branch(sharp, 0, rng))
        with self.assertRaises(ValueError):
            paired.branch(sharp, 1, rng)

    def test_equal_expected_loss_and_gradient_even_when_clipping(self):
        old = np.log(np.array([.35, .1, .35, .2], np.float32))
        q = torch.from_numpy(paired.counts(old)).double()/paired.DRAWS
        v = np.array([.75, -.5, -1., .25])
        # Condition on each sampled nonfavorite. Reverse which arm
        # actually occurred. Both must integrate to exactly the same loss.
        rows, weights = [], []
        for i in (1, 2, 3):
            pair = paired.branch(old, i, Random(0))
            rows.append((pair, -.25, v[i], v[0]))
            reverse = paired.Fork(0, i, 1-pair.mass, pair.old[::-1])
            rows.append((reverse, -.25, v[0], v[i]))
            weights.extend([q[i], q[i]*q[0]/(1-q[0])])
        staged = paired.table(rows+[None])
        for shifted in ([0.]*4, [2., -2., .3, 1.], [-2., 2., 1., .5]):
            logits = (torch.tensor(old, dtype=torch.float64)+torch.tensor(shifted)).requires_grad_()
            logp = logits.log_softmax(0)
            ratio = (logp-torch.from_numpy(old)).exp()
            adv = torch.from_numpy(v)+.25
            expected = (q*torch.minimum(ratio*adv, ratio.clamp(.8, 1.2)*adv)).sum()
            ordinary = torch.linspace(1., 2., len(staged), requires_grad=True)
            terms = paired.surrogate(logp.expand(len(staged), -1), ordinary, staged)
            actual = torch.stack(weights)@terms[:-1]
            torch.testing.assert_close(actual, expected, rtol=1e-12, atol=1e-12)
            self.assertEqual(float(terms[-1].detach()), 2.)
            ordinary_grad, actual_grad = torch.autograd.grad(actual+terms[-1], (ordinary, logits),
                                                             retain_graph=True)
            self.assertEqual(ordinary_grad.tolist(), [0.]*6+[1.])
            torch.testing.assert_close(actual_grad, torch.autograd.grad(expected, logits)[0],
                                       rtol=1e-12, atol=1e-12)

    def test_target_skips_prompts_and_uses_real_terminal_before_horizon(self):
        def row(turn, actions=2, prompt=0):
            a = np.zeros(52, dtype=np.int16)
            a[1] = actions
            a[4:9] = 1, 1, turn, 2, 0
            a[18], a[28] = 1, prompt
            return a
        seq = SimpleNamespace(rows=[row(3), row(4), row(5, 1), row(5, prompt=1), row(6)],
                              result=-1, behavior=[(0., v) for v in [.1, .2, .3, .4, .5]])
        self.assertEqual(paired.target(seq, 0, 1), .2)
        self.assertEqual(paired.target(seq, 0), .5)
        self.assertEqual(paired.target(seq, 4), -1.)
        with self.assertRaises(ValueError):
            paired.target(seq, 2)
        with self.assertRaises(ValueError):
            paired.table([(paired.branch(np.log(np.array([.5, .5], np.float32)), 0, Random(0)),
                           0., float('nan'), 1.)])


if __name__ == '__main__':
    unittest.main()
