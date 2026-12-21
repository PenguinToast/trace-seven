from unittest import TestCase

from turn_scenarios import observed, policy


class ScenarioTest(TestCase):
    def test_average_votes_and_average_values_are_distinct(self):
        p = policy([.3,-.05,-.05,-.05])
        self.assertEqual((p['single'],p['cross']),(.25,1.))
        self.assertEqual((p['world'],p['corp'],p['both']),(.5,.5,.5))
        self.assertEqual(set(policy([None,1.,1.,1.]).values()),{.5})

    def test_ties_use_coin_but_reproduce_original_control(self):
        z = [dict(winner='runner'),dict(winner='corp')]
        d = observed([1.,-1.,1.,-1.],z)
        self.assertEqual((d['cross'],d['original']),(0.,.5))
        self.assertEqual(observed([None,1.,1.,1.],z)['original'],0.)

    def test_keep_one_axis_fixed(self):
        self.assertEqual(policy([1.,-.5,1.,-.5])['world'],.5)
        self.assertEqual(policy([1.,-.5,1.,-.5])['corp'],1.)
        self.assertEqual(policy([1.,1.,-.5,-.5])['world'],1.)
        self.assertEqual(policy([1.,1.,-.5,-.5])['corp'],.5)

    def test_full_and_truncated_outcomes_use_their_own_controls(self):
        z = [dict(winner='runner'),dict(winner='corp')]
        result = observed([1.,0.,0.,0.],z,z[::-1])
        self.assertEqual((result['single'],result['single_cut']),(-.125,.125))
        self.assertEqual(result['single_vs_cross'],.375)
