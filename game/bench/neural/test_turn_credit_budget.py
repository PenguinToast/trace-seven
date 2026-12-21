import itertools
import unittest

import numpy as np

from turn_credit_budget import budget, compare


class BudgetTest(unittest.TestCase):
    def test_explicit_independent_draws_and_baseline(self):
        p = np.array([.2,.5,.3])
        d = np.array([-5/7,2/7,0.])
        t = np.array([[.3,.5,.7],[.2,-.8,.3],[.4,.2,-.3]])
        z = np.sign(t)
        b = -.2
        terms = budget(p[:2],b,z[:,:2],t[:,:2,None])
        pairs, ordinary, held, separate = [], [], [], []
        for i,j,k in itertools.permutations(range(3)):
            g = (t-b)*d
            pairs.append((g[i]@p)**2)
            separate.append((g[i,0]*p[0]+g[j,1]*p[1])**2)
            ordinary.append(sum(p[x]*p[y]*((g[i,x]+g[j,y])/2)**2
                                for x,y in itertools.product(range(3),repeat=2)))
            base = ((t[j]+t[k])/2)@(p*d**2)/(p@d**2)
            held.append(((t[i]-base)**2*d**2)@p)
        for key, vals in zip(('paired','twice','held','separate'),(pairs,ordinary,held,separate)):
            self.assertAlmostEqual(terms[key][0],np.mean(vals))

    def test_deterministic_oracle_and_equal_scale(self):
        t = np.tile([-.5,.5], (3,1))
        terms = budget([.7,.3],.9,np.sign(t),np.stack([t,2*t],axis=2))
        np.testing.assert_allclose(terms['oracle'],terms['paired'])
        result = compare({k:v[None,:] for k,v in terms.items()})
        np.testing.assert_allclose(result['scaled_vs_pair'],0.,atol=1.e-12)
        self.assertLess(result['vs_pair'][0,1],0.)
        self.assertLess(result['vs_two'][0,0],0.)
