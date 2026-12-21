"""Verify that remaining choices on a nonbinary menu are accounted for."""
import unittest

import numpy as np

from turn_credit_direction import moments


class DirectionTest(unittest.TestCase):
    def test_exact_menu_and_held_out_targets(self):
        p = np.array([.5,.3,.05,.15])
        u = np.array([-.375,.625,0.,0.])
        z = np.array([[1,-1,1,1],[1,1,-1,1],[-1,1,1,-1]])
        t = np.array([[.4,-.2,.6,-.7],[.1,.7,-.1,.2],[-.2,.9,.2,-.8]])
        result = moments(p[:2], -.1, z[:,:2], t[:,:2,None])
        g = (t+.1)*(u-p@u)
        truth = (z*(u-p@u))@p
        energy = (g**2@p).mean()
        align = np.mean([(g[i]@p)*truth[j] for i in range(3) for j in range(3) if i!=j])
        self.assertAlmostEqual(result['risk'][0], energy-2*align)
        self.assertAlmostEqual(result['sampling'][0], np.mean((g-g@p[:,None])**2@p))
        self.assertNotAlmostEqual(result['energy'][0], energy/.8)
        # Reversing the perturbation reverses both scores, leaving risk unchanged.
        reverse = moments(p[1::-1], -.1, z[:,1::-1], t[:,1::-1,None])
        for k in result:
            np.testing.assert_allclose(result[k], reverse[k])

    def test_baseline_shifts_sampling_but_not_mean_or_alignment(self):
        z = np.array([[1,-1],[1,1],[-1,1]])
        target = z[:,:,None]*.7
        a,b = [moments([.2,.6],v,z,target) for v in [-.5,.9]]
        self.assertNotAlmostEqual(a['sampling'][0], b['sampling'][0])
        for name in ('alignment','repeat','continuation','paired_risk'):
            np.testing.assert_allclose(a[name], b[name], atol=1.e-14)
        with self.assertRaisesRegex(ValueError,'inputs'):
            moments([.8,.3],0.,z,target)
