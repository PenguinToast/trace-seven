"""Training-only prediction of paired continuations and held winner contrasts."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_actions_score as score


class Predictions(unittest.TestCase):
    def setUp(self):
        rng = np.random.default_rng(92)
        self.x = rng.normal(size=(144, 12))
        self.query = rng.normal(size=(17, 12))
        self.k = score.contrast(rng.integers(0, 6, (144, 2)), 6)
        self.t = score.contrast(rng.integers(0, 6, (17, 2)), 6)
        self.y = rng.normal(size=(144, 2, 6))
        self.z = rng.normal(size=144)

    def test_reversing_proposals_negates_every_estimate(self):
        ref, full, heads = score.predict(self.x, self.k, self.y, self.z, self.query, self.t)
        a, b, h = score.predict(self.x, self.k, self.y, self.z, -self.query, -self.t)
        for first, other in [(a, ref), (b, full), *[(h[k], v) for k, v in heads.items()]]:
            np.testing.assert_allclose(first, -other, atol=1e-12)
        self.assertGreater(np.linalg.norm(full-ref), 1e-3)

    def test_only_next_round_learns_the_action_basis_and_no_test_outcomes(self):
        ref, full, heads = score.predict(self.x, self.k, self.y, self.z, self.query, self.t)
        other = self.y.copy()
        other[:, 0] *= -3
        _, v, h = score.predict(self.x, self.k, other, self.z, self.query[:1], self.t[:1])
        np.testing.assert_allclose(full[:1, 1], v[:, 1], atol=1e-12)
        np.testing.assert_allclose(h['plan'], heads['plan'][:1], atol=1e-12)
        a, b, flip = score.predict(self.x, self.k, self.y, -self.z, self.query, self.t)
        np.testing.assert_array_equal(a, ref)
        np.testing.assert_array_equal(b, full)
        np.testing.assert_allclose(heads['plan'], -flip['plan'])
        other[:, 1] = 0
        with self.assertRaisesRegex(ValueError, 'independent response'):
            score.predict(self.x, self.k, other, self.z, self.query, self.t)

    def test_partialing_out_action_kind_absorbs_a_linear_copy(self):
        rng = np.random.default_rng(764)
        copy = rng.normal(size=(6, 12))
        args = self.x, self.k, self.y, self.z, self.query, self.t
        _, baseline, h = score.predict(*args)
        _, changed, adjusted = score.predict(self.x+self.k@copy, self.k, self.y, self.z,
                                               self.query+self.t@copy, self.t)
        np.testing.assert_allclose(changed, baseline, atol=1e-10)
        for key in ('unrestricted','variance','plan'):
            np.testing.assert_allclose(adjusted[key], h[key], atol=1e-10)


class Score(unittest.TestCase):
    def setUp(self):
        self.index = np.tile(np.arange(0,430,3),4)
        self.slots = np.repeat(np.arange(4),144)
        self.pair = score.Paired(self.index,self.slots)

    def test_keep_paired_indices_together_and_count_empty_roots(self):
        valid = np.ones(576, dtype=bool)
        delta = np.repeat([1., -1., 1., -1.], 144)
        self.assertEqual(self.pair.estimate(delta, valid)['interval95'], [0., 0.])
        valid[0] = False
        wins = np.ones((576,2), int)
        wins[1:,0] = 0
        report = score.choices(self.pair, wins, valid, {'plan':-np.ones(576)})
        self.assertEqual(report['heads']['plan']['switches'], 575)
        self.assertEqual(report['n'], 576)
        self.assertAlmostEqual(report['heads']['plan']['vs_favorite']['mean'], 100*575/576)
        wins[0,0] = 0
        with self.assertRaisesRegex(ValueError, 'absent'):
            score.choices(self.pair, wins, valid, {'plan':-np.ones(576)})

    def test_exclude_both_proposals_but_keep_other_categories(self):
        valid = np.ones(576, dtype=bool)
        target = np.tile([1., 2., 3.], (576, 1))
        result = score.losses(self.pair, valid, target, target*0, target,
                              kinds=np.tile([1,0], (576,1)))
        self.assertEqual(result['gain']['mean'], 9.)
        with self.assertRaisesRegex(ValueError, 'registration'):
            score.Paired(self.index[::-1], self.slots)


if __name__ == '__main__':
    unittest.main()
