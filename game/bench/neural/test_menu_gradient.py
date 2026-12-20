"""Validate the local logit gradient and the normalization on independent draws."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import menu_gradient as study


class MenuGradientTest(unittest.TestCase):
    def test_actual_move_and_independent_draw_match_masked_log_probability_derivatives(self):
        h = np.array([[2., 3.], [0., -3.], [4., 1.], [10., 20.]])
        logits = np.array([-1., 0., .2, -np.inf])
        p = np.exp(logits)/np.exp(logits).sum()
        mean = p @ h
        data = dict(chosen=h[[2]]-mean, draw=h[[0]]-mean, mean=mean[None], context=np.array([[.3, .4]]))
        for arm, scale in [('menu', mean), ('linear', 1.), ('context', data['context'][0])]:
            def logp(w):
                x = logits + (h*scale) @ w
                return (x-np.log(np.exp(x).sum()))[[2, 0]]
            delta = 1e-5
            expected = np.stack([(logp(v)-logp(-v))/(2*delta) for v in np.eye(2)*delta], axis=1)
            np.testing.assert_allclose(np.vstack(study.feature(data, [0], arm)), expected, atol=1e-8)

    def test_fit_refits_independent_draw_scale_on_repeated_whole_games(self):
        data = dict(game=np.array([1, 2, 2, 1]), seat=np.array([0, 0, 1, 0]), count=np.array([2]*4),
                    z=np.array([-1, 1, -1, -1]), v=np.array([.25, .75, 0., -.5]),
                    chosen=np.array([[1., 0.], [0., 1.], [30., 40.], [3., 4.]]),
                    draw=np.array([[2., 3.], [2., 1.], [11., 10.], [-1., 2.]]))
        lane = study.reduce_lane(data, 0, 'linear')
        np.testing.assert_allclose(lane.actor, [[-1.15-1.5, -2.], [0., .25]])
        np.testing.assert_allclose(lane.terminal, [[-1.25-1.5, -2.], [0., .25]])
        weights = np.array([[1., 1.], [2., 0.], [1., 3.]])
        out = study.fitted([lane, lane], weights)
        for w, direction in zip(weights, out, strict=True):
            ids = [0, 3]*int(w[0])+[1]*int(w[1])
            raw = w @ lane.actor
            np.testing.assert_allclose(direction, raw/np.sqrt(np.mean((data['draw'][ids] @ raw)**2)))
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            study.evaluate([[lane], [lane]], [weights, weights])


if __name__ == '__main__':
    unittest.main()
