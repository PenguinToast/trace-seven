"""Exact tiny-tree checks for the transfer estimators in E1429–30."""
from itertools import product
import unittest

import numpy as np

import setup_window as s


class SetupWindow(unittest.TestCase):
    def test_unforked_horizon_uses_first_available_menu_or_final_result(self):
        from setup_free import horizon
        turn = np.array([1, 1, 2, 4, 4, 5])
        value = np.array([.15, .3, .55, .2, .8, .9])
        for win in (0., 1.):
            residual = win-value
            expected = np.array([.2, .2, .9, win, win, win])-value
            np.testing.assert_allclose(horizon(turn, residual, 3), expected)
            # The missing third turn uses the first menu of the fourth.
            expected = np.array([.2, .2, .2, win, win, win])-value
            np.testing.assert_allclose(horizon(turn, residual, 2), expected)
        with self.assertRaises(ValueError):
            horizon(turn, residual, 0)

    def test_anchor_corrects_nonuniform_challenger(self):
        p = np.array([.15, .6, .25])
        returns = np.array([[0., .8, 1.], [.2, .7, 0.], [.9, .5, 1.]])
        result = np.zeros(3)
        for i, u in ((0, .25), (2, .75)):
            m = s.study.Menu(p, None, 1, i, u, .4, returns[None, [1, i]])
            result += u*s.setup.paired(m)
        np.testing.assert_allclose(result, p@returns)

    def test_adaptive_turn_tree_all_interventions_and_early_terminal(self):
        # The first draw can end the game. Otherwise the first two
        # decisions are this turn and the third is on the following turn.
        masks = np.array([[1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 1, 1]])
        expected = np.zeros(len(masks))
        observed, total = np.zeros(len(masks)), np.zeros(len(masks))
        for history in [(0,), *((1, *tail) for tail in product(range(2), repeat=2))]:
            terminal = float(history in ((0,), (1, 0, 1)))
            length = len(history)
            ratios, prob = [], 1.
            for t, choice in enumerate(history):
                p = np.array([.25, .75]) if t == 0 or history[t-1] else np.array([.5, .5])
                x = np.array([[1.], [-1.]])
                moves = np.array([[.1*(t+1)]])
                q = p*np.exp((moves@x.T)[0])
                q /= q.sum()
                ratio = s.likelihood(p, x, choice, moves)
                self.assertAlmostEqual(ratio[0], q[choice]/p[choice])
                ratios.append(ratio)
                prob *= p[choice]
            r = np.stack(ratios)
            baseline = np.array([.4, .7, .2+.3*history[1] if length > 1 else .5])[:length]
            change, weight = s.integrate(np.array([3, 3, 4])[:length], r, terminal-baseline, 3)
            expected += prob*terminal*(np.where(masks[:, :length], r.T, 1.).prod(1)-1)
            observed += prob*change[0]
            total += prob*weight[0]
        np.testing.assert_allclose(total, 1., atol=1e-14)
        np.testing.assert_allclose(expected, observed, atol=1e-14)
        self.assertGreater(abs(observed[4]-observed[2]-observed[3]), 1e-5)

    def test_absent_start_does_not_move_intervention_forward(self):
        change, weight = s.integrate(np.array([1, 3, 4]), np.full((3, 1), 1.25), np.ones(3), 2)
        np.testing.assert_array_equal(change, [[0, 0, 0, .25, .25]])
        np.testing.assert_array_equal(weight, change+1)
        with self.assertRaises(ValueError):
            s.likelihood(np.array([1., 0.]), np.eye(2), 1, np.eye(2))


if __name__ == '__main__':
    unittest.main()
