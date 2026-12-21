"""Tests for full-turn targets, held-out returns and paired delay controls."""
from types import SimpleNamespace
import unittest

import numpy as np

from learning import credit
from turn_returns import observe
from turn_credit_study import returns, other, terms, curve, donor_totals, group, summarize


def example(index):
    def line(r):
        missing = (r+index)%3
        return dict(root=dict(moves=[4, 7]), turn=3,
                    actual={'4':dict(winner='runner' if r else 'corp'),
                            '7':dict(winner='corp' if (index+r)%2 else 'runner')},
                    tapes={'4':[[3, True, .3]]*missing + [[4, True, -.25]],
                           '7':[[3, False, .1], [4, False, .6]]+[[4, True, .35]]*(2-missing)})
    return [line(r) for r in range(3)]


class TurnCreditTest(unittest.TestCase):
    def test_full_tail_reproduces_actual_actor_credit_skipping_forced_prompts(self):
        frames = [dict(i=0, branch='actual', side='runner', root=False, candidate=1, count=count,
                       turn=t, main=m) for count,t,m in [(2,3,True),(2,3,False),(1,4,True),
                                                         (4,4,False),(2,4,True),(3,5,True)]]
        values = [.1, .5, .75, -.3, -.6, .8]
        tape = {}
        observe(frames, values, tape)
        tail, delays = returns(tape[0, 1], 3, -1)
        self.assertEqual(delays, (0, 1, 0, 3, 4))
        for k, start in enumerate((0,1,3,4,5,6)):
            seq = SimpleNamespace(rows=[[0, 3]]+[[0, f['count']] for f in frames[start:]],
                                  result=-1, behavior=[(.0, .4)]+[(.0, v) for v in values[start:]])
            credit(seq, .8, .95)
            self.assertEqual(seq.advantages[0], np.float32(tail[k]-.4))
        self.assertEqual(returns([], 6, 1)[1], (0,0,0,0,0))
        with self.assertRaisesRegex(ValueError, 'critic'):
            observe([dict(frames[0], side='corp')], [0.], {})

    def test_capture_rejects_changed_outcomes_durations_and_disordered_landmarks(self):
        from copy import deepcopy
        from turn_returns import check
        def end(move):
            return dict(i=0, candidate=move, world=-1, branch='actual',
                        kind='terminal', winner='runner', steps=275)
        expected = [dict(index=1, corp='medium', turn=3, root=dict(moves=[4, 5]),
                         actual={'4': end(4), '5': end(5)})]
        row = dict(deepcopy(expected[0]), tapes={'4': [[3, False, .2], [4, True, .5]], '5': []})
        check([row], expected, expected, 1)
        for change in (dict(winner='corp'), dict(steps=276)):
            altered = deepcopy(row)
            altered['actual']['4'].update(change)
            with self.assertRaisesRegex(ValueError, 'Different replay'):
                check([altered], expected, expected, 1)
        row['tapes']['4'].reverse()
        with self.assertRaisesRegex(ValueError, 'tape'):
            check([row], expected, expected, 1)

    def test_lucky_own_continuation_is_not_held_out_evidence(self):
        z = np.array([[1.,0.,0.]])
        self.assertEqual(terms(z,z)[0,3], 0.)
        self.assertEqual(terms(z,z)[0,4], 0.)
        self.assertAlmostEqual(terms(z,z)[0,0], 1/3)
        self.assertEqual(terms(z,z)[0,1], 0.)
        with self.assertRaises(ValueError):
            other(z[:, :2])

    def test_blend_risk_and_independent_draw_cross_products(self):
        rng = np.random.default_rng(1216)
        x,y = rng.uniform(-1,1,(2,10,3))
        z = rng.integers(-1,2,(10,3))
        a,b,c = curve(x,y,z).T
        for alpha in (0., .2, .6, 1.):
            t = (1-alpha)*x + alpha*y
            stats = terms(t,z)
            np.testing.assert_allclose(stats[:,0], stats[:,1]+stats[:,2])
            np.testing.assert_allclose(stats[:,0]-terms(x,z)[:,0], alpha*(a+b)+alpha**2*c, atol=1e-14)
            for i in range(len(t)):
                explicit = np.mean([t[i,j]**2-2*t[i,j]*z[i,k] for j in range(3) for k in range(3) if j!=k])
                self.assertAlmostEqual(stats[i,0], explicit)

    def test_delete_removes_both_donor_and_recipient(self):
        matrix = np.array([[999., 4., 2., 0.], [1.,999.,-2.,1.], [4.,1.,999.,0.], [3.,4.,-1.,999.]])
        totals = donor_totals(matrix)
        for i, removed in enumerate([None, 0, 1, 2, 3]):
            use = [k for k in range(4) if k != removed]
            expected = sum(np.mean([matrix[j,k] for k in use if k != j]) for j in use)
            self.assertAlmostEqual(totals[i], expected)

    def test_clusters_recompute_both_grids_and_keep_no_root_games(self):
        parts = [example(i) for i in range(5)]
        sums, lag, term = group(parts)
        self.assertTrue(term[:,:,:,3].any())
        self.assertEqual(lag.shape, (5,3,2,5))
        for j in range(5):
            dropped = group(parts[:j]+parts[j+1:])[0]
            for label, v in sums.items():
                self.assertAlmostEqual(v[1+j], dropped[label][0])
        stats = summarize([([0,2,4,6,8],sums,lag,term), ([1,3,5,7,9],sums,lag,term)])
        self.assertEqual((stats['games'], stats['roots']), (144,10))
        self.assertAlmostEqual(stats['estimates']['turn_vs_shuffled']['mean'], 2*sums['turn_vs_shuffled'][0]/144)
