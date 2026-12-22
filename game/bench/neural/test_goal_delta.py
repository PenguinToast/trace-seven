"""Check the clocks, information boundary and controls for E1423."""
import unittest

import numpy as np
import torch

import goal_delta as g


class GoalDelta(unittest.TestCase):
    def test_unplayed_round_expires_goal_and_does_not_shift_horizons(self):
        games = np.array([0, 0, 0, 0, 1, 1])
        turns = np.array([2, 2, 4, 5, 1, 2])
        levels = np.arange(6)[:, None]
        roots, group, phase = g.windows(games, turns)
        np.testing.assert_array_equal(roots, [0, 2, 4])
        np.testing.assert_array_equal(group, [0, 0, 1, 1, 2, 2])
        np.testing.assert_array_equal(phase, [0, 0, 0, 1, 0, 1])
        at = g.resources.successors(games, turns)[roots]
        delta, seen = g.changes(turns[roots], levels, roots, turns[at], levels[at], at >= 0)
        np.testing.assert_array_equal(seen, [[False, True], [True, False], [True, False]])
        self.assertFalse(delta[~seen].any())
        self.assertAlmostEqual(delta[0, 1, 0], np.arcsinh(2.))
        with self.assertRaises(ValueError):
            g.windows(np.zeros(2), np.array([2, 1]))

    def test_held_boards_cannot_fit_centers_or_scales_and_ending_keeps_prior(self):
        x = np.array([-5, -5, -2, 4, 7, 99, 77, 0.])[:, None, None]*np.ones((1, 2, 1))
        seen = np.ones((len(x), 2), dtype=bool)
        seen[-1] = False
        seen[-2, 1] = False
        train = np.arange(len(x)) < 5
        c, s, prior, labels = g.prototypes(x, seen, train)
        np.testing.assert_equal(labels[-1], prior)
        self.assertEqual(prior.max(), .4)
        x[~train] *= -3
        d, r, p, y = g.prototypes(x, seen, train)
        np.testing.assert_equal(c, d)
        np.testing.assert_equal(s, r)
        np.testing.assert_equal(p, prior)
        np.testing.assert_equal(y[train], labels[train])
        self.assertFalse(np.array_equal(y[-2], labels[-2]))

    def test_shuffle_keeps_phase_exposure_and_excludes_held_labels(self):
        sizes = np.tile([[3, 0], [2, 2], [2, 3], [2, 2]], (8, 1))
        groups = np.repeat(np.arange(len(sizes)), sizes.sum(1))
        phase = np.repeat(np.tile([0, 1], len(sizes)), sizes.flatten())
        train = np.arange(len(sizes)) > 5
        learner = np.arange(len(sizes)) // 16
        seen = np.tile([[1, 0], [1, 0], [1, 1], [1, 1]], (8, 1)).astype(bool)
        perm = g.shuffled(train, learner, groups, phase, seen)
        np.testing.assert_equal(np.sort(perm), np.arange(len(sizes)))
        np.testing.assert_equal(perm[~train], np.flatnonzero(~train))
        self.assertTrue((perm != np.arange(len(sizes))).any())
        for x in (learner, seen, sizes):
            np.testing.assert_equal(x[perm], x)

    def test_same_menu_responds_to_command_and_phase_with_no_padded_mass(self):
        head = g.Executor(1)
        with torch.no_grad():
            head.weight[0, 0, 0] = 2.
            head.weight[1, 1, 0] = -2.
        moves = torch.tensor([[[1.], [0.], [1000.]]]).expand(2, -1, -1)
        base = torch.tensor([[.5, .5, 0.]]).expand(2, -1).log()
        p = head(moves, base, torch.tensor([0, 1])).exp()
        self.assertFalse(p[:, 2].any())
        self.assertGreater(p[0, 0, 0], .8)
        self.assertLess(p[1, 0, 1], .2)
        torch.testing.assert_close(p[:, 0, 2:], torch.full((2, 2), .5))
        torch.testing.assert_close(p.sum(1), torch.ones(2, 4))

    def test_choice_only_enters_next_posterior_and_never_the_next_window(self):
        prior = np.array([.5, .2, .2, .1])
        logs = np.log([[.5, .2, .1, .8], [.2]*4, [.4]*4])
        weights = g.beliefs(logs, np.array([1, 1, 2]), prior)
        np.testing.assert_allclose(weights[[0, 2]], [prior, prior])
        joint = prior*np.exp(logs[0])
        np.testing.assert_allclose(weights[1], joint/joint.sum())

    def test_new_movement_uses_physical_deltas_and_requires_both_openings(self):
        # The first trajectory changes by 2 then stays. The second starts
        # the same way but adds 6. The horizons use different RMS scales.
        delta = np.array([[[[[2.], [2.]], [[2.], [8.]]]]])
        seen = np.ones(delta.shape[:-1], bool)
        centers = np.array([[[1.], [.5]], [[1.], [2.]]])
        scale = np.array([[2.], [4.]])
        cost, paired = g.movement(delta, seen, centers, scale)
        self.assertTrue(paired.all())
        np.testing.assert_equal(cost[0, 0, :, 2], [[0., 2.25], [2.25, 0.]])
        seen[..., 0, 0] = False
        _, paired = g.movement(delta, seen, centers, scale)
        np.testing.assert_equal(paired[0, 0], [False, True, False])

    def test_external_steering_centers_command_and_counts_early_ends(self):
        p = np.array([[1., 1., 0., 0.], [.9]*4])
        contrast = np.tile([1., 1., -1., -1.], (2, 2, 2, 1))
        valid = np.ones((2, 2, 2), bool)
        valid[0, :, 1] = False
        np.testing.assert_allclose(g.steering(p, contrast, valid), [[.5, .25], [0., 0.]])
        np.testing.assert_allclose(g.steering(p, contrast+10, valid), [[.5, .25], [0., 0.]])
        np.testing.assert_allclose(g.steering(1-p, -contrast, valid), [[.5, .25], [0., 0.]])


if __name__ == '__main__':
    unittest.main()
