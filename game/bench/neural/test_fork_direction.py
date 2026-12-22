"""Check direction and held policy gain by direct enumeration of every move."""
from dataclasses import replace
import unittest

import numpy as np

import fork_direction as d


class DirectionTest(unittest.TestCase):
    def setUp(self):
        self.p = np.array([.25, .57, .18])
        z = np.array([[1., -1.], [1., 2.], [-2., .5]])
        self.x = z-self.p@z
        self.returns = np.array([[.3, .7, 0.], [.8, .6, 1.], [.1, .2, 0.]])
        self.before = .43

    def menu(self, b, u):
        return d.Menu(self.p, self.x, 1, b, u, self.before, self.returns[None, [1, b]])

    def test_direct_and_mixture_proposals_recover_exact_menu_gradient_and_gain(self):
        moves = np.array([[.3, -.1], [1., .2], [0., 0.]])
        q = self.p*np.exp(moves@self.x.T)
        q /= q.sum(1, keepdims=True)
        for u in (.75, self.p[0]/(1-self.p[1])):
            gradient, change = np.zeros((3, 2)), np.zeros(3)
            for menu in (self.menu(0, u), self.menu(2, 1-u)):
                first, other, p = d.terms(menu)
                gradient += menu.u*(p*first[0]+(1-p)*other[0])
                gain, moved, _ = d.gains(menu, moves)
                change += menu.u*gain
                np.testing.assert_allclose(moved, abs(q-self.p).sum(1)/2, atol=1e-14)
            np.testing.assert_allclose(gradient, ((self.returns-self.before)*self.p[:, None]).T@self.x)
            np.testing.assert_allclose(change, (q-self.p)@self.returns[:, -1], atol=1e-14)

    def test_fit_holds_all_steps_to_same_training_scale(self):
        menus = [self.menu(0, .75), self.menu(2, .25)]
        # Keep a different draw and a different representation in each dimension.
        menus = [replace(m, values=np.concatenate([m.values, 1.-m.values]),
                         x=m.x*(i+1)) for i, m in enumerate(menus)]
        moves = d.direction([None, *menus], np.random.default_rng(1))
        self.assertEqual(moves.shape, (2, d.SEEDS+1, 3, 2))
        rms = np.sqrt(np.mean([(moves@m.x.T)**2@m.p for m in menus], axis=0))
        np.testing.assert_allclose(rms, d.RMS, atol=1e-12)
        for k in range(2):
            a, b = menus
            expected = sum((m.values[k]-m.before).T @ (m.x[[m.a, m.b]]*
                           [[m.p[m.a]], [m.p[m.b]/m.u]]) for m in (a, b))
            scale = np.sqrt(np.mean([(expected@m.x.T)**2@m.p for m in menus], axis=0))
            np.testing.assert_allclose(moves[k, 0], d.RMS*expected/scale[:, None])

    def test_scoring_outcomes_do_not_enter_update_or_filter_the_denominator(self):
        self.assertEqual((len(d.TRAIN), len(d.HELD)), (286, 144))
        self.assertFalse(set(d.TRAIN) & set(d.HELD))
        rows = [None]*d.N
        rows[d.TRAIN[0]] = self.menu(0, .75)
        rows[d.TRAIN[1]] = self.menu(2, .25)
        target = self.menu(0, .75)
        rows[d.HELD[0]] = target
        before, _, counts = d.evaluate(rows, 1, 0)
        self.assertEqual(counts, [2, 1])
        self.assertEqual(before.shape[0], 144)
        self.assertFalse(before[1:].any())
        self.assertTrue(before[0].any())
        rows[d.HELD[0]] = replace(target, values=1.-target.values)
        after, _, _ = d.evaluate(rows, 1, 0)
        np.testing.assert_array_equal(before[..., 1], after[..., 1])
        np.testing.assert_array_equal(before[..., 0], -after[..., 0])

    def test_degenerate_fit_rejected(self):
        menu = self.menu(2, .25)
        with self.assertRaisesRegex(ValueError, 'Degenerate'):
            d.direction([replace(menu, x=menu.x*0)], np.random.default_rng(1))


if __name__ == '__main__':
    unittest.main()
