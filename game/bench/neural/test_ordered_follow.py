from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ordered_follow as order


class OrderedFollow(unittest.TestCase):
    def test_strictly_earlier_opening_without_skipped_turns_or_game_leakage(self):
        game = np.array([0, 0, 0, 0, 0, 0, 1, 1])
        turn = np.array([2, 2, 2, 3, 3, 5, 6, 7])
        rows = order.anchors(game, turn)
        np.testing.assert_array_equal(rows['within'], [-1, 0, 0, -1, 3, -1, -1, -1])
        np.testing.assert_array_equal(rows['across'], [-1, -1, -1, 0, -1, -1, -1, 6])
        with self.assertRaisesRegex(ValueError, 'Unordered'):
            order.anchors(game, turn[::-1])

    def test_kind_and_temperature_center_on_all_copies_in_each_menu(self):
        n = np.array([3, 2])
        kind = np.array([0, 1, 0, 1, 0])
        mass = np.array([.125, .375, .5, 0., 1.])
        x, p, start = order.menus(n, kind, mass)
        np.testing.assert_allclose(x[0, :2], [.375, -.375])
        self.assertEqual(x[2, 0], x[0, 0])
        self.assertAlmostEqual(x[2, 2]-x[0, 2], np.log(4))
        np.testing.assert_allclose(np.add.reduceat(p[:, None]*x, start, axis=0), 0, atol=1e-12)

    def test_context_uses_fit_menus_only_and_removes_action_kind(self):
        rng = np.random.default_rng(7)
        n = np.full(30, 4)
        x, p, start = order.menus(n, np.tile([0, 1, 1, 2], len(n)), np.full(n.sum(), .25))
        fit = np.arange(30) < 25
        features = rng.normal(size=(len(x), 9))
        base, share = order.coordinates(features, x, p, n, fit, rank=4)
        # Menu constants and pure kind directions must leave the subspace unchanged.
        adjusted = features+x @ rng.normal(size=(4, 9))+np.repeat(rng.normal(size=(30, 9)), n, axis=0)
        other, _ = order.coordinates(adjusted, x, p, n, fit, rank=4)
        np.testing.assert_allclose(other @ other.T, base @ base.T, atol=1e-10)
        adjusted = features.copy()
        adjusted[start[25]:] *= 8
        other, fraction = order.coordinates(adjusted, x, p, n, fit, rank=4)
        self.assertEqual(fraction, share)
        np.testing.assert_array_equal(other[:start[25]], base[:start[25]])
        self.assertTrue(0 < share < 1)

    def test_skew_prefers_an_order_and_symmetric_cannot(self):
        earlier, later = np.array([[1., -1, 0]]), np.array([[0., 1, -1]])
        skew = order.interaction(earlier, later)
        same = order.interaction(earlier, later, symmetric=True)
        self.assertGreater((earlier @ skew @ later.T).item(), 0.)
        for matrix, sign in ((skew, -1), (same, 1)):
            np.testing.assert_array_equal(earlier @ matrix @ later.T, sign*(later @ matrix @ earlier.T))

    def test_recover_cycle_at_equal_motion_without_observing_held_labels(self):
        # Fully crossed four-kind choices. A direct preference coexists with
        # a small matching effect and a strong directional cycle.
        row = np.arange(320)
        n = np.full(len(row), 4)
        fit = row < 160
        kind = np.tile(np.arange(4), len(n))
        x, p, start = order.menus(n, kind, np.full(len(kind), .25))
        earlier, later = row//4 % 4, row % 4
        h = x[start+earlier, :-1]
        cycle = np.array([0., 1., 0., -1.])[(later-earlier) % 4]
        y = .1*later + .2*(earlier == later) + cycle

        def estimate(target):
            return order.directions(x, p, n, start+later, h, target, fit, row//16 % 4)

        original = estimate(y)
        altered = estimate(np.where(fit, y, -100*y))
        held = (start+later)[~fit]
        for name, score in original.items():
            np.testing.assert_array_equal(score, altered[name])
            self.assertAlmostEqual(np.sqrt(np.mean(score[held]**2)), order.RMS)
            signal = np.mean(score[held]*cycle[~fit])
            if name == 'skew':
                self.assertGreater(signal, .03)
            elif name in ('direct', 'symmetric'):
                self.assertAlmostEqual(signal, 0.)
        direct = original['direct'][held]
        for name in ('skew', 'symmetric', 'shuffle'):
            lag = original[name][held] - np.sqrt(.75)*direct
            self.assertAlmostEqual(np.dot(lag, direct), 0.)


if __name__ == '__main__':
    unittest.main()
