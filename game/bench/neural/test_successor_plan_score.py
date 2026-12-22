"""Test horizon changes on public round boundaries and paired ordinary draws."""
import unittest

import numpy as np

import successor_plan_score as study
from test_successor_window import field


class SuccessorPlan(unittest.TestCase):
    def test_crossed_paths_switch_only_at_the_round_boundary(self):
        turn = np.array([1, 2, 2, 3, 3, 4])
        ratios = np.array([[1.2, .5, .9, 1.1], [.7, .3, 1.2, .9], [1.5, 1.1, .6, 1.],
                           [.5, .9, 1.4, 1.25], [1.2, 1.3, .8, .75], [1.6, .95, 1.1, .2]])
        residual = np.array([1., .7, -.1, .3, -.4, .6])
        gains, weights = study.cross(turn, ratios, residual, 2)
        for i, (first, second) in enumerate(((0, 2), (0, 3), (1, 2), (1, 3), (0, 0), (1, 1))):
            # Explicit chronological products for both main decisions in
            # each round and varying pre-decision baselines.
            a, b = ratios[1:3, first]
            c, d = ratios[3:5, second]
            u = (a-1)*.7 - a*(b-1)*.1
            v = (c-1)*.3 - c*(d-1)*.4
            np.testing.assert_allclose(gains[i], [u, v, u+a*b*v])
            np.testing.assert_allclose(weights[i], [a*b, c*d, a*b*c*d])

    def test_skipped_start_still_consumes_one_round(self):
        ratios = np.array([[1.4, .7, .5, 1.2]])
        gains, weights = study.cross(np.array([3]), ratios, np.ones(1), 2)
        np.testing.assert_allclose(gains[:, 2], [-.5, .2, -.5, .2, .4, -.3])
        np.testing.assert_array_equal(weights[:, 0], 1.)
        np.testing.assert_array_equal(weights[:, 1], weights[:, 2])

    def test_interaction_and_rolling_control_use_the_same_windows(self):
        data, controls = field()
        slots = [dict(model2=s['model2'], soft2=s['shuffle2'], model1=s['direct2'], soft1=s['model2'])
                 for s in controls]
        r = study.measure(data, slots, held=2)
        earlier = study.prior.measure(data, controls, held=2)
        self.assertEqual(r['windows'], 143*4*6)
        for phase in study.prior.PHASES:
            self.assertAlmostEqual(r['scores']['rolling_model'][phase]['pp'],
                                   earlier['scores']['model2'][phase]['pp'])
        # Two occupied starts, four empty. The first start has two menus.
        for name, change in [('MM', 1.), ('MS', 1.75), ('SM', -1.), ('SS', -.75),
                             ('SS_minus_MM', -1.75), ('interaction', -.5),
                             ('rolling_soft_minus_model', -3.)]:
            result = r['scores'][name]['both']
            np.testing.assert_allclose(result['paired95'], [change*50/6]*2)
        self.assertAlmostEqual(r['weights']['MS']['both']['peak'], 2.25)


if __name__ == '__main__':
    unittest.main()
