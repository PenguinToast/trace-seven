"""Exact small-policy checks for two-turn probability ratios."""
from itertools import product
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import goal_window as w


class GoalWindow(unittest.TestCase):
    def test_reweight_random_intervals_and_mask_padding(self):
        net = w.gd.Executor(1).double()
        with torch.no_grad():
            net.weight[0, :, 0] = torch.tensor([0., 1., 2., -1.])
        z = torch.tensor([[[0.], [1.], [999.]]]*3)
        probs = torch.tensor([[.25, .75, 0.]]*3)
        ratios = np.exp(w.log_ratios(net, z, probs, torch.tensor([0, 0, 1]), torch.tensor([0, 1, 1])))
        np.testing.assert_allclose(.25*ratios[0]+.75*ratios[1], 1.)
        np.testing.assert_allclose(ratios[1]/ratios[0], np.exp([0., 1., 2., -1.]))
        np.testing.assert_allclose(ratios[2], 1.)

    def test_exact_two_turn_tree_with_history_and_early_exit(self):
        # A second move follows branches 0 and 1, branch 2 is terminal.
        q = np.array([[.25, .5, .25], [.5, .25, .25], [.5, .5, 0.], [.0, .25, .75]])
        later = np.array([[.7, .3, .9, .2], [.3, .7, .1, .8]])
        rows = list(product(range(2), repeat=2)) + [(2, 0)]
        a = np.array([q[:, i]*3 for i, _ in rows])
        b = np.array([2*(later[i] if j else 1-later[i]) if i < 2 else np.ones(4) for i, j in rows])
        loss = np.random.default_rng(1424).random((5, 3, 4))
        valid = np.array([[True, True]]*4+[[False, False]])
        got = w.estimates((a, a, b), loss, valid)
        self.assertTrue(all(x[-1] == 0 for x in got.values()))
        self.assertFalse(got['later_clicks'].any())
        observed = np.mean(got['carry_new_movement'][:-1])*2/3
        expected = 0.
        for first, second, target in product(range(4), repeat=3):
            for k, (i, j) in enumerate(rows[:-1]):
                diff = (later[i, first]-later[i, second]) * (1 if j else -1)
                expected += q[first, i]*diff*(loss[k, 2, target]-loss[k, 2, first])/64
        self.assertAlmostEqual(observed, expected)

    def test_local_steering_does_not_imply_cross_turn_interaction(self):
        same = np.ones((8, 4))
        varied = np.arange(32).reshape(8, 4)/16
        loss = np.broadcast_to(varied[:, None], (8, 3, 4))
        effects = w.estimates((same, same, varied), loss, np.ones((8, 2), bool))
        self.assertTrue(effects['carry_new_movement'].any())
        self.assertFalse(effects['interaction'].any())


if __name__ == '__main__':
    unittest.main()
