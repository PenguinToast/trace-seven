"""The last-layer update uses legal menu probabilities and game-level exposure."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import step_fit as fit


class FinalPolicyStep(unittest.TestCase):
    def test_terminal_and_bootstrapped_credit_do_not_cross_interleaved_games(self):
        result = fit.credit(np.array([1, 2, 1, 2, 2]), np.array([1, -1, 1, -1, -1]),
                            np.array([.1, -.1, .6, .2, -.5]))
        np.testing.assert_allclose(result[:, 0], [.9, -.9, .4, -1.2, -.5])
        np.testing.assert_allclose(result[:, 1], [.82, -.58, .4, -1.1, -.5])

    def test_group_identical_cards_across_labels_and_formats_only(self):
        x = dict(identity='one', cards=dict(a=1, b=2))
        y = dict(identity='two', cards=dict(c=2))
        keys = fit.partition([(x, y), (dict(x, cards=dict(b=2, a=1), name='b', format='open'), y),
                              (dict(x, cards=dict(a=2, b=1)), y), (x, dict(y, identity='three'))])
        self.assertEqual(keys[0], keys[1])
        self.assertEqual(len(set(keys)), 3)

    def test_ragged_scores_and_fisher_match_finite_difference(self):
        # Include one choice with negligible probability and large menu offsets.
        counts = np.array([2, 4, 3])
        idx = np.array([0, 3, 8])
        x = np.random.default_rng(610).normal(size=(9, 5))
        logits = np.array([2., 1., -8., -5., -4., -90., 31., 30., 32.])
        scores, p = fit.centered(x, logits, counts)
        offset = fit.starts(counts)
        shift = np.arange(5)/4
        def logp(t):
            return fit.logprob(logits+t*(x @ shift), offset, counts)
        eps = .0001
        np.testing.assert_allclose((logp(eps)-logp(-eps))[idx]/(2*eps), scores[idx] @ shift,
                                   rtol=1e-7)
        kl = fit.measure(logits, offset, counts, 1.)
        fisher = scores.T @ (scores*p[:, None])
        self.assertAlmostEqual(sum(kl(eps*(x @ shift)) + kl(-eps*(x @ shift)))/eps**2,
                               shift @ fisher @ shift, places=6)
        np.testing.assert_allclose(np.add.reduceat(scores*p[:, None], offset, axis=0), 0., atol=1e-12)

    def test_trust_limit_is_per_game_and_holds_at_both_temperatures(self):
        logits = np.array([0., 0., 0., 0., 0., 0.])
        shift = np.tile([1., -1.], 3)
        game, count = np.array([1, 0, 1]), np.full(3, 2)
        scale, kl = fit.calibrate(logits, shift, count, game, 2)
        for t in (1., .6):
            expected = np.log(np.cosh(scale/t))
            self.assertAlmostEqual(kl[str(t)]['mean'], expected*1.5)
            self.assertAlmostEqual(kl[str(t)]['max'], expected*2)
            self.assertLessEqual(kl[str(t)]['mean'], .12)
        self.assertAlmostEqual(kl['0.6']['mean'], .12, places=6)
        with self.assertRaises(ValueError):
            fit.calibrate(logits, np.zeros_like(shift), count, game, 2)

    def test_unseen_outcomes_cannot_change_their_own_fold_direction(self):
        rng = np.random.default_rng(41)
        ids = np.arange(15)
        game = np.tile(ids, 2)
        side = np.zeros_like(game)
        rows = np.column_stack((game, side, side+2, game % 2, (-1)**game))
        features = rng.normal(size=(len(game)*2, fit.WIDTH)).astype('f')
        def run(records):
            table = (features, np.zeros(len(features)), records, side, ids, 'fixture')
            return fit.fit_seat([table, table], 0, ids)['terminal']
        a, first = run(rows)
        other = rows.copy()
        other[game % 5 == 0, 4] *= -1
        b, second = run(other)
        self.assertGreater(np.linalg.norm(a-b), 1e-6)
        # With a zero value baseline the fold scores must simply change sign.
        np.testing.assert_allclose(first['cross_folds'][0]['points'],
                                   -np.array(second['cross_folds'][0]['points']))
        # Change features of the opposite seat instead to verify isolation.
        extra = np.column_stack((game, side+1, side+2, game % 2, -((-1)**game)))
        t = (np.vstack((features, -features)), np.zeros(2*len(features)), np.vstack((rows, extra)),
             np.tile(side, 2), ids, 'fixture')
        actual, _ = fit.fit_seat([t, t], 0, ids)['terminal']
        np.testing.assert_array_equal(actual, a)


if __name__ == '__main__':
    unittest.main()
