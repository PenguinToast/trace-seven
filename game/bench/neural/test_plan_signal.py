import unittest

import numpy as np

from plan_signal import preceding, moments, bases, projections


class SignalTest(unittest.TestCase):
    def test_separate_within_and_across_without_own_or_future_move(self):
        x = np.array([[1.,2],[2,0],[1,-1],[1,1],[3,1],[2,-2]])
        g = np.array([0,0,0,0,0,1])
        t = np.array([1,1,2,2,3,1])
        a = np.array([.1,.2,.3,-.4,.5,.6])
        one = preceding(x,g,t,1)
        two = preceding(x,g,t,2)
        np.testing.assert_array_equal(one,[[0,0],[1,2],[0,0],[1,-1],[0,0],[0,0]])
        np.testing.assert_array_equal(two-one,[[0,0],[0,0],[3,2],[3,2],[0,0],[0,0]])
        d = bases(x,a,one,two)
        _,n,score = projections(x,a,one,two,g,d)
        np.testing.assert_array_equal(n,[5,1])
        for k in ['within','across','both']:
            matrix = moments(x,a,{'within':one,'across':two-one,'both':two}[k])
            self.assertAlmostEqual(np.linalg.eigvalsh(matrix)[-1],score[k].sum())
            self.assertEqual(score[k][1],0)
        self.assertAlmostEqual(score['direct'].sum(),np.linalg.norm(x.T@a))

    def test_quadratic_term_matches_exact_conditional_ratio(self):
        projections = np.array([.3,-.25,.1,.9])
        expected = projections[-1]*projections[:-1].sum()
        eps = .0001
        scale = .45*eps
        d = scale*projections
        ratio_delta = np.tanh(np.arctanh(d[:-1]).sum())*d[-1]
        self.assertAlmostEqual(ratio_delta/scale**2,expected)
