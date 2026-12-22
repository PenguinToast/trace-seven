import unittest

import numpy as np
import torch

import turn_trend as trend


class TrendTest(unittest.TestCase):
    def test_shifts_are_symmetric_bounded_and_preserve_impossible_moves(self):
        rng = np.random.default_rng(42)
        p = rng.dirichlet(np.ones(8), size=100)
        q = rng.dirichlet(np.ones(8), size=100)
        def scores(x):
            return np.pad(np.log(x).astype('f'), ((0,0),(0,3)), constant_values=-np.inf)

        plus, minus, tv = trend.contrast(scores(q), scores(p))
        a, b = np.exp(plus), np.exp(minus)
        self.assertTrue((a[:, 8:] == 0).all() and (b[:, 8:] == 0).all())
        np.testing.assert_allclose(.5*(a+b)[:, :8], p, atol=1e-7)
        for shifted in (a, b):
            np.testing.assert_allclose(shifted.sum(1), 1, atol=1e-6)
            np.testing.assert_allclose(.5*np.abs(shifted[:, :8]-p).sum(1), tv, atol=1e-7)
            self.assertTrue(((shifted[:, :8]/p >= .09999) & (shifted[:, :8]/p <= 1.90001)).all())
        self.assertTrue(((a[:, :8]-p)*(p-q)).sum() > 0)
        plain, back, none = trend.contrast(scores(p), scores(p))
        np.testing.assert_array_equal(plain, scores(p))
        np.testing.assert_array_equal(back, scores(p))
        self.assertTrue((none == 0).all())
        with self.assertRaisesRegex(ValueError, 'legal actions'):
            trend.contrast(plus, np.zeros_like(minus))

    def test_nonmain_and_forced_never_tilt_and_new_turn_resets(self):
        cfg = trend.config('pilot', 0, 1)
        rows = []
        for job in cfg['jobs']:
            g = trend.Game(job, torch.zeros(1), cfg['seed'])
            answers = []
            for j, (main, turn) in enumerate([(False,1),(True,1),(True,1),(False,1),(True,2)]):
                moves = (0,0,0) if j == 0 else (0,1,2)
                f = dict(side='runner', kind='decision', row=str(j), steps=j+1, turn=turn,
                         branch='live', world=-1, count=1 if j==0 else 3, main=main)
                answers.append(g.act(f, moves, 0. if not j else .25))
            expected = {'base':[0,0,0], 'further':[1,1,1], 'back':[2,2,2],
                        'first':[1,0,1], 'later':[0,1,0]}[job['arm']]
            self.assertEqual(answers, [0,*expected[:2],0,expected[2]])
            g.end = dict(steps=6, winner='runner')
            rows.append(g.result())
        self.assertEqual(trend.validate(rows,cfg), 5*len(rows))
        rows[1]['tally']['changed'] -= 1
        with self.assertRaisesRegex(ValueError, 'intervention'):
            trend.validate(rows,cfg)


if __name__ == '__main__':
    unittest.main()
