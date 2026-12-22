"""Exact finite-menu checks of multi-turn credit estimators."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_control as fork
import turn_variance as turn


class ActionControl(unittest.TestCase):
    def test_controls_cancel_on_ragged_legal_menus(self):
        # Enumerate every joint draw, including a zero-probability bin.
        z = np.array([[1, 2], [3, -1], [2, -3], [9, 6], [-1, -1]], float)
        p = np.array([.25, .75, .5, 0, .5])
        mass = 0.
        avg = 0.
        for a in range(2):
            for b in (0, 2):
                weight = p[a]*p[b+2]
                starts, groups, score, controls = turn.design(np.array([2, 3]), z, p, np.array([a, b]))
                np.testing.assert_equal(starts, [0, 2])
                np.testing.assert_equal(groups, [0, 0, 1, 1, 1])
                np.testing.assert_allclose(np.add.reduceat(controls, starts, axis=0), 0, atol=1e-14)
                np.testing.assert_allclose(score.ravel()+p, np.eye(5)[a]+np.eye(5)[2+b])
                avg += weight*controls
                mass += weight
        self.assertEqual(mass, 1.)
        np.testing.assert_allclose(avg, 0, atol=1e-14)
        with self.assertRaises(ValueError):
            turn.design(np.array([2, 3]), z, p, np.array([0, 1]))

    def test_each_proposal_recovers_the_full_policy_gradient(self):
        # One rare challenger and an exact tie for favorite. Vary a
        # common offset too. The full gradient cannot depend on it.
        rng = np.random.default_rng(1336)
        scores = np.array([.4, -.7, .4, -5., .2])
        z = rng.normal(size=(5, 7))
        labels = rng.normal(size=(5, 3))
        p = np.exp(scores)/np.exp(scores).sum()
        exact = (labels.T*p)@(z-p@z)
        for offset in (0, 3.5):
            y = labels+offset
            plain = (y.T**2*p)@((z-p@z)**2).sum(-1)
            for target in ('actual', 'projected'):
                avg = np.zeros((2, 3, 7))
                ms = np.zeros((3, 3))
                total = np.zeros((3, 3))
                for b in range(1, 5):
                    moves = [0, b]
                    mass, u, v = fork.proposal(scores, moves)
                    np.testing.assert_allclose(p, mass)
                    proposal = u if target == 'actual' else v
                    _, _, joint, diff = fork.estimators(mass, moves, proposal, z, y[moves])
                    avg += proposal*np.stack((joint, diff))
                    ms[:, 1] += proposal*np.sum(joint**2, axis=-1)
                    ms[:, 2] += proposal*np.sum(diff**2, axis=-1)
                    total += u*fork.energy(mass, moves, u, proposal, z, y[moves])
                ms[:, 0] = plain
                np.testing.assert_allclose(avg[0], exact, atol=1e-14)
                np.testing.assert_allclose(avg[1], exact, atol=1e-14)
                np.testing.assert_allclose(total, ms)

    def test_two_moves_remove_all_draw_noise_with_fixed_outcomes(self):
        scores = np.array([0., .5])
        moves = [1, 0]
        p, u, v = fork.proposal(scores, moves)
        self.assertEqual((u, v), (1., 1.))
        y = np.array([[[.7], [-.1]], [[.3], [-.5]]])
        _, _, joint, diff = fork.estimators(p, moves, v, np.eye(2), y)
        np.testing.assert_allclose(joint, diff)
        np.testing.assert_allclose(diff[0], diff[1])
        with self.assertRaises(ValueError):
            fork.proposal(scores, [1, 1])


if __name__ == '__main__':
    unittest.main()
