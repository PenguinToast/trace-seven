"""Check regularized future choice and propagation at public turn boundaries."""
import unittest

import numpy as np

import successor_plan as study


class SoftPlanner(unittest.TestCase):
    def test_regularized_optimum_by_enumeration_ignores_zero_mass(self):
        scores = np.array([[.5, -.5], [1., 0.], [1e6, 1e6], [9., 9.], [9., 9.]])
        p = np.array([.25, .75, 0., .5, .5])
        start = np.array([0, 3])
        price = .3
        change = study.soft_gain(scores, p, start, price)
        r = np.linspace(.00001, .99999, 100001)
        q = np.column_stack((r, 1-r))
        objective = (q-p[:2])@scores[:2] - price*(q*np.log(q/p[:2])).sum(1)[:, None]
        np.testing.assert_allclose(change[0], objective.max(0), atol=1e-9)
        np.testing.assert_allclose(change[1], 0., atol=1e-12)
        np.testing.assert_allclose(change, study.soft_gain(scores+12., p, start, price), atol=1e-12)
        with self.assertRaises(ValueError):
            study.soft_gain(scores, p, start, 0.)

    def test_priced_draws_realize_the_fitted_regularized_gain(self):
        # Distinct scales and insertion order catch swapped clocks or policies.
        p = np.array([.2, .3, .5])
        x = np.array([[.2, .2], [.5, -.2], [-.1, .4]])
        w = np.array([[1., .5], [-.2, -.1], [-.1, -.7], [.6, -.5]])
        scores = x@w.T
        rms = np.sqrt(p@((scores-p@scores)**2))
        names = ['model1', 'model2', 'soft1', 'soft2']
        moves = {names[i]: .1*w[i]/rms[i] for i in (3, 2, 0, 1)}
        price = .23
        tilted = study.at_price(moves, dict(rms=rms.tolist(), price=price))
        matrix = np.stack([tilted[name] for name in names])
        ratios = np.stack([study.windows.likelihood(p, x, i, matrix) for i in range(len(p))])
        q = p[:, None]*ratios
        np.testing.assert_allclose(q.sum(0), 1.)
        realized = ((q-p[:, None])*scores - price*q*np.log(ratios)).sum(0)
        np.testing.assert_allclose(realized, study.soft_gain(scores, p, np.array([0]), price)[0])

    def test_backup_includes_only_followups_before_horizon(self):
        gain = np.arange(12).reshape(6, 2)
        jump = np.array([0, 1, 0, -1, 3, -1])
        np.testing.assert_array_equal(study.continuation(gain, jump),
                                      [[2, 3], [0, 4], [6, 7], [0, 0], [0, 0], [0, 0]])

    def test_second_turn_makes_setup_valuable_only_with_improved_choice(self):
        # Zero expected change at the next menu under the original actor.
        # Only setup leads there. The other alternative ends immediately.
        reward = np.array([0., .5])
        same = np.zeros((2, 1))
        advance = np.array([[0.], [1.]])
        project = np.array([[0., 0.], [1., 0.]])
        jump = np.array([1, -1])
        moves = np.array([[-.25], [.25], [-1.], [1.]])
        ref = study.base.compose(reward, same, advance, depth=2)
        plan = study.plan(reward, same, advance, project, jump, moves, np.full(4, .5),
                          np.array([0, 2]), .5, 2)
        np.testing.assert_allclose(plan[:, 0], ref[:, 0])
        self.assertAlmostEqual(plan[1, 1]-ref[1, 1], .5*np.log(np.cosh(1.)), places=12)


if __name__ == '__main__':
    unittest.main()
