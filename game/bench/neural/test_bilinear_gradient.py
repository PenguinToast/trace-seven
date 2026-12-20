"""Compare the projected E789 calculation to literal resampled games."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bilinear_gradient as study
import menu_gradient as prior


def fixture():
    rng = np.random.default_rng(789)

    def lane(offset):
        return dict(game=offset+np.array([0, 1, 1, 0, 1, 0]), seat=np.array([0, 0, 0, 1, 0, 0]),
                    count=np.full(6, 3), z=np.array([1, -1, -1, -1, -1, 1]),
                    v=np.array([.4, -.5, .5, .75, -.25, .8]),
                    **{k: rng.normal(size=(6, 3)) for k in ('context', 'chosen', 'draw')})
    return [[lane(0), lane(2)] for _ in range(2)], [
        np.array([[1., 1.], [2., 0.], [0., 2.]]), np.array([[1., 1.], [0., 2.], [1., 1.]])]


class BilinearGradientTest(unittest.TestCase):
    def test_resampled_games_match_explicit_outer_products_and_refitted_rms(self):
        tables, weights = fixture()
        sizes, scores = study.evaluate(tables, 0, 'bilinear', weights)

        def replay(lane, b, j):
            data = tables[j][lane]
            for k, ids in enumerate(([0, 5], [1, 2, 4])):
                # Explicit .8 recursion for each two- or three-choice trajectory.
                terminal = ([.6, .2], [-.5, -1.5, -.75])[k]
                actor = ([.56, .2], [-.08, -1.35, -.75])[k]
                for _ in range(int(weights[lane][b, k])):
                    for i, t, a in zip(ids, terminal, actor, strict=True):
                        move, sample = (np.outer(data[key][i], data['context'][i])
                                        for key in ('chosen', 'draw'))
                        yield move, sample, t, a

        for i in (0, 1):
            for b in range(3):
                fit = [row for j in range(2) for row in replay(1-i, b, j)]
                direction = sum(x*a for x, _, _, a in fit)
                direction /= np.sqrt(np.mean([np.sum(d*direction)**2 for _, d, _, _ in fit]))
                for j in range(2):
                    test = list(replay(i, b, j))
                    self.assertEqual(len(test), sizes[i, j, b])
                    for t, name in enumerate(study.TARGETS, 2):
                        expected = sum(np.sum(direction*row[0])*row[t] for row in test)
                        self.assertAlmostEqual(scores[name][i, j, b], 1000*expected)

    def test_both_controls_match_e752_and_fold_overlap_is_rejected(self):
        tables, weights = fixture()
        for arm in ('linear', 'context'):
            groups = [[prior.reduce_lane(t[i], 0, arm) for t in tables] for i in (0, 1)]
            sizes, scores = prior.evaluate(groups, weights)
            count, actual = study.evaluate(tables, 0, arm, weights)
            np.testing.assert_array_equal(count, sizes)
            for key in scores:
                np.testing.assert_allclose(actual[key], scores[key], atol=1e-9)
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            study.evaluate([[t[0], t[0]] for t in tables], 0, 'bilinear', weights)


if __name__ == '__main__':
    unittest.main()
