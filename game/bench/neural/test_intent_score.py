import unittest

import numpy as np

import intent_score as score


class Scores(unittest.TestCase):
    def test_shared_caps_cancel_separate_caps_bound_gains(self):
        def row(a, b, same=False):
            return dict(games=dict(left=dict(trace='x', winner=a), right=dict(trace='x' if same else 'y', winner=b)))
        d, summary = score.delta([row(None, None, True), row(None, 'corp'),
                                  row('runner', None), row('runner', 'corp')], 'left', 'right')
        np.testing.assert_array_equal(d, [0, 0, 1, 1])
        self.assertEqual(summary, dict(changed=3, gains=2, losses=0, cap_range_pp=[25., 75.]))

    def test_different_action_required_for_rank_gain(self):
        pair = dict(games=dict(future_named=dict(trace='x', winner='runner', event=dict(status='rank')),
                               future_rank=dict(trace='y', winner='corp')))
        with self.assertRaises(ValueError):
            score.delta([pair], 'future_named', 'future_rank')
        pair['games']['future_named']['event']['status'] = 'different'
        self.assertEqual(score.delta([pair], 'future_named', 'future_rank')[1]['gains'], 1)

    def test_missed_opportunity_and_unplanned_start_stay_in_denominator(self):
        table = np.zeros((2, 8, 4))
        table[0, 6] = [-1., .6, .3, 0.]
        s = dict(choices=dict(future_named=[0, 6, 'key']), games=dict(future_named=dict(event=None)),
                 statuses={0: {6: ['rank', 'absent', None, 'ordinary']}}, table=table)
        result = score.coverage([s, dict(choices=dict(future_named=[1, 0, None]))], 'future')
        self.assertAlmostEqual(result['fit_pp'], 7.5)
        self.assertEqual(result['live'], dict(unreached=1, unplanned=1))
        self.assertEqual(result['scoring'], dict(absent=1, unreached=1, ordinary=1))

    def test_recheck_joined_miss_without_an_unrecorded_move(self):
        row = dict(root=None, table=None, issue='no-root', names=[[], []],
                   choices=score.plan.select(None, None))
        outcome = dict(root=None, trace='a'*64, kind='terminal', winner='corp', steps=9, event=None)
        complete, = score.plan.join([row], [outcome.copy() for _ in score.ARMS])
        score.check(complete)
        complete['games']['future_named']['winner'] = 'runner'
        with self.assertRaises(ValueError):
            score.check(complete)

    def test_incomplete_field_rejected_before_sampling(self):
        with self.assertRaises(ValueError):
            score.report([])


if __name__ == '__main__':
    unittest.main()
