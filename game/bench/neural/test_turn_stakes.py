import unittest

import numpy as np

import turn_leverage
from stakes_growth import initial
from turn_stakes import config
from turn_stakes_score import compare, effects


def outcome(first, second):
    return {str(i): dict(kind='terminal', winner=winner)
            for i,winner in enumerate((first,second))}


def example(kinds):
    return dict(index=7, corp='hard', root=dict(moves=[0,1], kinds=kinds, turn=8),
                choices=dict(next=0, two=1, one=0, greedy=1), scores={},
                actual=outcome('corp','runner'))


class TestStakes(unittest.TestCase):
    def test_same_deals_and_only_public_trigger_changes(self):
        for grid in 'ab':
            early = config(grid, 'early', 32)
            late = config(grid, 'close', 32)
            self.assertEqual(len(late['jobs']),48)
            for job in late['jobs']:
                self.assertIs(job.pop('close'), True)
            self.assertEqual(early, late)
        with self.assertRaises(ValueError):
            config('a', 'late', 32)

    def test_run_direction_and_independent_future_scoring(self):
        for kinds, wanted in [(['run','play'],-1), (['play','run'],1), (['run','run'],0)]:
            r = example(kinds)
            x = turn_leverage.row(r, dict(four_next=1, four_two=0),
                                  [r['actual'],outcome('runner','corp'),r['actual']])
            self.assertEqual((x['split'],x['next_gain'],x['two_gain'],x['run_gain']), (4,1,0,wanted))
            self.assertEqual(x['signal'], 0.)

    def test_scaling_control_conditions_on_pair_without_hiding_missing_mass(self):
        old = dict(root=dict(probs=[.21,.07], greedy=7))
        observed = initial(old)['observer']
        self.assertAlmostEqual(observed['conditional'], .25)
        self.assertAlmostEqual(observed['mass'], .28)
        self.assertEqual(observed['greedy'], 7)
        self.assertNotIn('observer', old)
        with self.assertRaises(ValueError):
            initial(dict(root=dict(probs=[0.,0.],greedy=7)))

    def test_repeated_signal_differs_from_number_of_flips(self):
        r = example(['play','run'])
        good = effects(r, [r['actual'], r['actual']])
        noisy = effects(r, [r['actual'], outcome('runner','corp')])
        self.assertEqual((good['signal'], good['depth'], good['splits']), (1.,3,3))
        self.assertAlmostEqual(noisy['signal'], -1/3)
        self.assertEqual((noisy['depth'],noisy['splits']), (1,3))

    def test_unavailable_roots_remain_in_each_denominator(self):
        r = example(['run','play'])
        good = effects(r, [r['actual']]*2)
        actual = {'-1':dict(kind='terminal',winner='corp')}
        no = effects(dict(root=None, actual=actual, scores=None,
                          choices=dict.fromkeys(('next','one','two','greedy'),-1)), [actual]*2)
        draws = np.array([[2,0],[1,1],[0,2]])
        stats = compare([[good,no],[no,no]], [[good,good],[no,no]], draws)
        self.assertEqual(stats['pairs'],12)
        self.assertEqual(stats['close']['roots'],2)
        self.assertEqual(stats['difference']['depth'][0],25.)
        self.assertEqual(stats['difference']['signal'][0],.25)


if __name__ == '__main__':
    unittest.main()
