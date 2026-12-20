"""Check the one-dispatch variance estimator against finite sums and autograd."""
from itertools import permutations, product
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stratified_probe as study


class StratifiedProbeTest(unittest.TestCase):
    def test_grouping_is_stable_and_never_crosses_frame_seat_or_typed_order(self):
        frame = [0]*49+[1, 0, 1, 0]
        seat = [0]*47+[1, 1, 0, 0, 0, 0]
        kinds = [(8, 2)]*50+[(2, 8), (8, 2), (2, 8)]
        phase = [3]*53
        grouped = list(study.groups(frame, seat, kinds, phase, 'typed'))
        self.assertEqual(grouped, [list(range(32)), list(range(32, 40)), list(range(40, 44)),
                                   [44, 45], [47, 48], [49, 51], [50, 52]])
        self.assertIn([*range(32, 47), 50], list(study.groups(frame, seat, kinds, phase, 'seat')))

    def test_order_recovery_does_not_depend_on_choice(self):
        mass = np.array([[0., .3, 0., .7]]*4)
        kinds, p = study.ordered(mass, np.array([.3, .7, .7, .3]), np.array([0, 1, 0, 1]))
        np.testing.assert_array_equal(kinds, [[1, 3], [1, 3], [3, 1], [3, 1]])
        np.testing.assert_allclose(p, [.3, .3, .7, .7])
        with self.assertRaisesRegex(ValueError, 'Ambiguous'):
            study.ordered(np.array([[0., .5, .5]]), np.array([.5]), np.array([0]))

    def test_archive_dispatch_matches_refills_and_skips_forced_menus(self):
        choices = [[0, 1, 0], [0], [0], [1, 1, 0], [0, 1], [0], [0]]
        game = np.array([0, 1, 0, 2, 0, 3, 4, 3, 4, 3])
        count = np.array([1, 1, 2, 1, 2, 2, 2, 2, 2, 1])
        scores = np.column_stack([game, np.zeros(10), count, np.ones(10)])
        data = dict(game=[0, 0], seat=[0, 0], count=[2, 2], phase=[1, 1])
        ticks, pick = study.dispatch(scores, choices, 2, data, 0)
        np.testing.assert_array_equal(ticks, [1, 2])
        np.testing.assert_array_equal(pick, [1, 0])
        scores[[2, 3]] = scores[[3, 2]]
        with self.assertRaisesRegex(ValueError, 'dispatch'):
            study.dispatch(scores, choices, 2, data, 0)

    def test_importance_correction_and_centering_match_exact_binary_variance(self):
        p = np.array([.29, .64])
        vectors = np.array([[[1., -.5], [-2., 1.]], [[3., 1.], [.5, .2]]])
        prediction = np.array([[.2, -.6], [-.8, .3]])
        for m in (2, 4, 8, 16, 32):
            exact = estimated = centered = 0.
            marginals = np.zeros(2)
            for pick in product((0, 1), repeat=2):
                chosen = np.asarray(pick)
                independent = np.prod(np.where(chosen == 0, p, 1.-p))
                # Enumerate ordered stratum pairs and integrate both jitters.
                joint = 0.
                for a, b in permutations(range(m), 2):
                    left = min(1., max(0., m*p[0]-a))
                    right = min(1., max(0., m*p[1]-b))
                    joint += (left if not pick[0] else 1.-left)*(right if not pick[1] else 1.-right)
                joint /= m*(m-1)
                marginals += joint*(chosen == 0)
                change, = study.ratio_change(m, p, chosen, [0], [1])
                self.assertAlmostEqual(independent*(1.+change), joint)
                u, v = vectors[np.arange(2), chosen]
                exact += (joint-independent)*np.sum((u+v)**2)
                estimated += 2*independent*change*(u @ v)
                centered += 2*independent*change*((u-prediction[0]) @ (v-prediction[1]))
            np.testing.assert_allclose(marginals, p)
            self.assertAlmostEqual(exact, estimated)
            self.assertAlmostEqual(exact, centered)

    def test_shared_weight_gram_matches_log_probability_autograd(self):
        torch.manual_seed(810)
        policy = torch.nn.Sequential(torch.nn.LayerNorm(5), torch.nn.Linear(5, 5),
                                     torch.nn.GELU(), torch.nn.Linear(5, 2)).double()
        x = torch.randn(4, 2, 5, dtype=torch.float64)
        seat = np.array([0, 1, 1, 0])
        pick = np.array([1, 0, 1, 0])
        weights = tuple(policy.parameters())[:5]
        with torch.no_grad():
            h, d, p = study.factors(x, seat, weights)
        score = policy(x)[np.arange(4), :, seat].log_softmax(1)[np.arange(4), pick]
        actual = torch.stack([torch.autograd.grad(s, policy[1].weight, retain_graph=True)[0].flatten()
                              for s in score])
        i, j = np.indices((4, 4)).reshape(2, -1)
        c = (pick == 0)-p
        gram = study.dot(h, d, i, j)*c[i]*c[j]
        np.testing.assert_allclose(gram.reshape(4, 4), (actual @ actual.T).numpy(), atol=1e-12)


if __name__ == '__main__':
    unittest.main()
