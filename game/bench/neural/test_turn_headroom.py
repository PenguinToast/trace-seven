import itertools
import unittest

import numpy as np

from turn_headroom import measures, SCALES


class PairedOpportunity(unittest.TestCase):
    def test_optimal_full_deal_gain_between_expected_estimators(self):
        for lose,win in ((.1,.1),(.25,.05),(.07,.17),(0.,1.),(.5,0.)):
            weights = {-1:lose,0:1-lose-win,1:win}
            stats = sum(np.prod([weights[i] for i in d])*np.array(measures(d,True))
                        for d in itertools.product(weights,repeat=3))
            gap = win-lose
            self.assertAlmostEqual(stats[2],gap**2)
            self.assertAlmostEqual(stats[3],gap*(win**2+2*win*weights[0]))
            self.assertAlmostEqual(stats[4],win)
            self.assertLessEqual(stats[3],max(gap,0.)+1.e-12)
            for s,upper in zip(SCALES,stats[5:],strict=True):
                self.assertAlmostEqual(upper-max(gap,0.),(abs(gap)-s)**2/(4*s))

    def test_missing_root_and_held_draw(self):
        self.assertEqual(measures([0,0,0],False),[0]*8)
        # If both other repeats favor a switch, it can still lose.
        self.assertEqual(measures([1,-1,1],True)[3],-1/3)
        self.assertEqual(measures([1,0,0],True)[3],0.)
