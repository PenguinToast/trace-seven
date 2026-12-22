"""Tests for the direct fork distribution and additional inference cost."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stratified_fork as study
from stratified_score import costs


class StratifiedTest(unittest.TestCase):
    def test_sorted_proportional_draw_with_ties_and_reordered_arms(self):
        # Stable favorite is index 1. The other three are 4:3:1.
        logits = np.log([1., 4., 3., 4.])
        with patch.object(study, 'Random') as rng:
            for i, move in enumerate([3]*4+[2]*3+[0]):
                rng.return_value.random.return_value = (i+.5)/8
                self.assertEqual(study.proposal(logits, 'test'), ([1, move], False))
            self.assertEqual(study.proposal([1000., 0.], 'test'), ([0, 1], False))
        for invalid in ([0.], [0., np.inf], [1., 0., -1000.]):
            with self.assertRaises(ValueError):
                study.proposal(invalid, 'test')

    def test_charge_the_other_arm_and_do_not_duplicate_past_rows(self):
        # A consumes 2 rows through the next two rounds, crossing both
        # clocks in the same row. B ends before any later voluntary main.
        root = dict(tick=3, future=[[.1, .1], []], ticks=[[5, 5], []])
        full, live, extra = costs(root, [14, 8], .75)
        self.assertEqual(full, 12.5)
        np.testing.assert_array_equal(live, [2.5, 2.5, 8.5])
        np.testing.assert_array_equal(extra, [3.5, 3.5, 5.5])
        self.assertEqual(full+extra[-1], 14+8-4)
        for bad in ([3, 5], [4, 14], [6, 5], [6]):
            with self.assertRaises(ValueError):
                costs(dict(root, ticks=[bad, []]), [14, 8], .75)

    def test_immediate_terminal_needs_no_additional_observations(self):
        full, live, extra = costs(dict(tick=10, future=[[], []]), [11, 11], .25)
        self.assertEqual(full, 11)
        np.testing.assert_array_equal(live+extra, np.zeros(3))


if __name__ == '__main__':
    unittest.main()
