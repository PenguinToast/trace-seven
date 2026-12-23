"""Test setup payoffs, folds and the two-turn interaction."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_complements as q


class Complementarity(unittest.TestCase):
    def test_individual_options_relative_to_chosen_opening(self):
        v = np.zeros(16)
        v[8], v[9], v[12], v[13] = .4, .3, .4, .9
        self.assertEqual(q.classify(v), ('combination', 8, 13))
        v[9] = .5
        self.assertEqual(q.classify(v), ('multiple', 8, 13))
        v[9] = .95
        self.assertEqual(q.classify(v), ('one', 8, 9))
        v[8] = .99
        self.assertEqual(q.classify(v), ('same', 8, 8))

    def test_holdout_never_selects_its_own_move(self):
        values = np.zeros((16, 4))
        values[6] = [1, 1, -.5, -.5]
        np.testing.assert_array_equal(q.held_out(values), [.5, .25, -.125])
        values[4, :2] = .1
        np.testing.assert_array_equal(q.held_out(values), [0, 0, 0])

    def test_turn_interaction_can_exceed_total_gain(self):
        def result(w):
            return dict(winner='runner' if w else 'corp')
        r = dict(choices=dict(base=0, release=128), base=result(True), release=result(False),
                 fixed=result(False), both=result(True))
        a = q.across(r)
        self.assertEqual((a['revision'], a['interaction'], a['gain']), (-1, 2, 1))
        r['choices']['release'] = 0
        with self.assertRaises(ValueError):
            q.across(r)


if __name__ == '__main__':
    unittest.main()
