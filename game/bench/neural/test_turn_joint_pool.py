from unittest import TestCase

import numpy as np

from turn_joint_pool import choices, outcomes


class PooledTest(TestCase):
    def test_early_prediction_stays_fixed_and_follow_up_retains_opening(self):
        # The second move wins late but the first looked better one turn earlier.
        z = np.array([[0.,1.],[1.,0.]])
        t = np.array([[[0.,.9],[.2,.3]],[[0.,.2],[.3,.8]]])
        self.assertEqual(outcomes(t,z),[0.,.5,.5,.5,1.,1.])
        self.assertEqual(outcomes(None,z),[.5]*6)

    def test_earlier_value_precedes_a_later_terminal(self):
        def path(m,w):
            return dict(one=dict(value=.4 if m==3 else -.6),
                        end=dict(candidate=m,world=w,kind='terminal',winner='corp' if m==3 else 'runner'))
        row = dict(root=dict(moves=[3,5]),paths=[path(m,w) for m in (3,5) for w in (0,1)])
        x = choices(row,row,row,row)
        np.testing.assert_allclose(x[:,0,0],[.4,-1])
        np.testing.assert_allclose(x[:,1,0],[-.6,1])
        row['paths'][0]['end']['kind']='invalid'
        self.assertIsNone(choices(row,row,row,row))
