"""Offline binary score reconstruction and exact conditional moments."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import binary_noise as noise
from update_transfer import tangent


class BinaryNoise(unittest.TestCase):
    def test_enumerate_both_draws(self):
        p, q = np.array([.5, .96, .02]), np.array([.6, .92, .035])
        first, exact, variance = noise.penalty(p, q)
        second = -noise.penalty(1-p, 1-q)[0]
        np.testing.assert_allclose(p*first+(1-p)*second, exact)
        np.testing.assert_allclose(p*(first-exact)**2+(1-p)*(second-exact)**2, variance)
        with self.assertRaises(ValueError):
            noise.penalty(np.array([1.]), np.array([.9]))

    def test_combined_gradients_match_direct_loss(self):
        p = np.array([.13, .5, .7, .02])
        q = np.array([.2, .3, .8, .015])
        a = np.array([.4, -.6, -.1, .07])
        def loss(logit, exact):
            r = 1/(1+np.exp(-logit))
            policy = -np.minimum(a*r/p, a*np.clip(r/p, .8, 1.2))
            entropy = -(r*np.log(r)+(1-r)*np.log(1-r))
            kl = (p*np.log(p/r)+(1-p)*np.log((1-p)/(1-r)) if exact
                  else r/p-1-np.log(r/p))
            return policy-.003*entropy+.2*kl

        z = np.log(q/(1-q))
        step = 1e-5
        before, after = [(loss(z+step, exact)-loss(z-step, exact))/(2*step) for exact in (False, True)]
        record = noise.contributions(p, q, a)
        np.testing.assert_allclose(record[3:6], [np.sum((before-after)**2), before@before, after@after],
                                   rtol=1e-8, atol=1e-12)

    def test_whole_game_credit_and_reconstructed_kl(self):
        logits = np.array([[[0., 1.]], [[.2, .9]], [[0., 1.3]]])
        vals = tangent(logits, np.array([2]), np.array([1]))[0]
        rows = np.array([[0, 0, 2, 6, 1, 0, *vals], [0, 0, 1, 2, 1, .8, *vals],
                         [0, 0, 4, 2, 1, -.5, *vals]])
        out = noise.game(rows, 0)
        p, q = [np.exp(x[0, 1])/np.exp(x[0]).sum() for x in (logits[0], logits[2])]
        # One intervening voluntary decision gives .8 * 1 + .2 * (-.5).
        expected = noise.contributions(np.array([p]), np.array([q]), np.array([np.float32(.7)]))
        np.testing.assert_allclose(out[1, 1], [2, 1, *expected])
        rows[0, 13] += .01
        with self.assertRaises(ValueError):
            noise.game(rows, 0)


if __name__ == '__main__':
    unittest.main()
