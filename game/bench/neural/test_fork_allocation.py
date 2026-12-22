"""Conditional moment, allocation and cost checks for E1371."""
import unittest

import numpy as np

import fork_allocation as trial


class Allocation(unittest.TestCase):
    def test_mass_and_distance_integrate_the_entire_menu(self):
        p = np.array([.3, .5, .2])
        options = np.array([[4.], [1.], [6.]])
        np.testing.assert_allclose(trial.priority(np.log(p), options), [.25, .5*(.3*9+.2*25)])
        roots = [None, dict(scores=np.log(p), actions=[1, 0])]
        first = trial.menus(roots, options)
        roots[1].update(actions=[1, 2], future=[-1, 1])
        np.testing.assert_array_equal(trial.menus(roots, options), first)

    def test_bootstrap_counts_include_ties_partial_duplicates_and_odd_totals(self):
        scores = np.array([2., 1., 4., 2., 3.])
        counts = np.array([[1]*5, [2, 2, 0, 2, 1], [0, 3, 4, 0, 0]])
        np.testing.assert_array_equal(trial.select(scores, counts),
                                      [[0, 0, 1, 0, 1], [2, 0, 0, 0, 1], [0, 0, 3, 0, 0]])

    def test_preserve_weighted_gradient_dispersion(self):
        p = np.array([.7, .2, .1])
        u, v = .5, .2/.3
        x = np.eye(3)
        labels = np.array([[.25], [-.4]])
        ordinary, paired, _ = (v/u)*trial.control.energy(p, [0, 1], v, v, x, labels)[0]
        delta = .25*(x[0]-p)+.4*(x[1]-p)
        self.assertAlmostEqual(ordinary-paired, (v/u)*.7*.3*(delta@delta))

    def test_random_matches_cost_within_learner_before_pooling(self):
        counts = np.tile([1, 1], (4, 1))
        score = np.array([1., 0.])
        energy = np.array([[[6., 1.]]*2, [[6., 1.]]*2])
        a = trial.totals(score, energy, np.array([8., 2.]), counts)
        b = trial.totals(score, 3*energy, np.array([2., 8.]), counts)
        result = trial.summarize(a+b)
        self.assertAlmostEqual(result['cost_share'], .5)
        self.assertAlmostEqual(result['readout']['capture'], .5)
        self.assertAlmostEqual(result['readout']['random'], (8+6)/40)
        self.assertAlmostEqual(result['readout']['lift_pp'], 15.)


if __name__ == '__main__':
    unittest.main()
