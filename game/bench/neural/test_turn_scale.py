"""Fixed choice-pair evaluation must preserve support and the original information set."""
import unittest

import numpy as np

from turn_scale import preference
from turn_scale_score import contrast, support


class FixedPairTest(unittest.TestCase):
    def test_outside_greedy_and_underflow(self):
        scores = np.array([0., -1001., -1000.])
        item = preference(scores, [1, 2])
        self.assertAlmostEqual(item['conditional'], 1/(1+np.exp(-1)))
        self.assertEqual(item['mass'], 0.)
        self.assertEqual(support([dict(root=dict(moves=[1, 2]), observer=item)]),
                         dict(roots=1, outside=1, mass=0.))
        with self.assertRaises(ValueError):
            preference(scores, [1, 1])

    def test_probability_shift_is_weighted_by_all_fresh_futures(self):
        row = dict(index=0, corp='hard', turn=3, root=dict(moves=[4, 1]), prefix='same', live=None)
        before = dict(row, observer=dict(conditional=.2))
        after = dict(row, observer=dict(conditional=.8))
        win, lose = dict(winner='runner'), dict(winner='corp')
        up, down = {'4':lose, '1':win}, {'4':win, '1':lose}
        result = contrast(before, after, [up, up, down])
        self.assertAlmostEqual(result['gain_pp'], 20.)
        self.assertAlmostEqual(result['changed'], .6)
        self.assertEqual(contrast(before, before, [up]*3)['gain_pp'], 0.)
        with self.assertRaisesRegex(ValueError, 'Runner histories'):
            contrast(before, dict(after, prefix='other'), [up]*3)
        with self.assertRaisesRegex(ValueError, 'three complete'):
            contrast(before, after, [up, up])

    def test_no_root_counts_as_zero(self):
        ended = dict(index=0, corp='guarded', turn=6, root=None, prefix='a', live=dict(winner='corp'),
                     observer=None)
        self.assertEqual(contrast(ended, ended, []), dict(gain_pp=0., changed=0.))
