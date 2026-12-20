"""A zero-sum state cost, its local policy derivative and two GAE clocks."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from anchor_credit import charges, shifts
from anchor_learner import frames, frozen


class Reference(unittest.TestCase):
    def test_sampled_correction_recovers_relative_entropy_gradient(self):
        logits = np.array([-.7, .8, .1])
        ref = np.log([.2, .2, .6])
        def logp(z):
            return z-np.log(np.exp(z).sum())
        def objective(z):
            p = logp(z)
            return -np.exp(p) @ (p-ref)
        live = logp(logits)
        kl, chosen = charges(np.tile(live, (3, 1)), np.tile(ref, (3, 1)), np.arange(3))
        np.testing.assert_allclose(kl, -objective(logits))
        # A later opponent singleton contributes no regularization.
        terms = [shifts(np.array([0, 1]), np.array([True, False]), np.array([k, 0.]),
                        np.array([r, 0.]))[0][0] for k, r in zip(kl, chosen)]
        p = np.exp(live)
        actual = (np.array(terms)*p) @ (np.eye(3)-p)
        expected = [(objective(logits+e)-objective(logits-e))/2e-5 for e in np.eye(3)*1e-5]
        np.testing.assert_allclose(actual, expected, atol=1.e-9)

    def test_zero_sum_opposing_windows_and_forced_rows(self):
        # Corp choice, Runner choice, Corp forced, Runner choice, Corp choice
        side, vol = np.array([0, 1, 0, 1, 0]), np.array([True, True, False, True, True])
        d = np.array([2., 3., 0., 5., 7.])
        actor, target = shifts(side, vol, d, d)
        np.testing.assert_allclose(actor, [-2+3+5-.8*7, -3+.8*(-5+7), 0, -5+7, -7])
        np.testing.assert_allclose(target, [-2+3+5-.95*7, -3+.95*(-5+7), 5-.95*7, -5+7, -7])
        _, undiscounted = shifts(side, vol, d, d, critic=1.)
        self.assertEqual(undiscounted[0], -undiscounted[1]-d[0])

    def test_same_policy_forced_rows_and_invalid_menus(self):
        p = np.array([[0., -np.inf], [-1., np.log1p(-np.exp(-1.))]])
        k, s = charges(p, p.copy(), np.array([0, 1]))
        np.testing.assert_array_equal(k, 0.)
        np.testing.assert_array_equal(s, 0.)
        with self.assertRaises(ValueError):
            charges(p, p[::-1], np.array([0, 1]))
        with self.assertRaises(ValueError):
            charges(p, p, np.array([1, 1]))

        hole = np.array([[np.log(.4), -np.inf, np.log(.6)]])
        with self.assertRaises(ValueError):
            charges(hole, hole, np.array([1]))

    def test_failed_reference_replay_restores_optimizer_storage_and_buffers(self):
        import torch
        model = torch.nn.BatchNorm1d(3)
        opt = torch.optim.Adam(model.parameters())
        model(torch.rand(4, 3)).square().mean().backward()
        opt.step()
        initial = {k: v.clone() for k, v in model.state_dict().items()}
        parent = {k: v + 1 for k, v in initial.items()}
        addresses = [v.data_ptr() for v in model.state_dict().values()]
        steps = [opt.state[p]['step'].item() for p in model.parameters()]
        with self.assertRaisesRegex(RuntimeError, 'interrupted'):
            with frozen(model, parent):
                self.assertFalse(model.training)
                self.assertTrue(all(torch.equal(parent[k], x) for k, x in model.state_dict().items()))
                raise RuntimeError('interrupted')
        self.assertTrue(model.training)
        self.assertEqual(addresses, [v.data_ptr() for v in model.state_dict().values()])
        self.assertEqual(steps, [opt.state[p]['step'].item() for p in model.parameters()])
        for k, v in model.state_dict().items():
            self.assertTrue(torch.equal(initial[k], v))

    def test_refill_does_not_restart_a_surviving_seat(self):
        games = [[(i, None)]*n for i, n in enumerate((2, 1, 2, 1))]
        batches = [[(j, i) for j, i, *_ in batch] for batch in frames(games, 2)]
        self.assertEqual(batches, [[(0, 0), (1, 0)], [(0, 1), (2, 0)], [(2, 1), (3, 0)]])


if __name__ == '__main__':
    unittest.main()
