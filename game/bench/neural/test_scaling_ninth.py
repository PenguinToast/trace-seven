"""E1294. Same policy ages on disjoint shuffles, honest denominators and clocks."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scaling_ninth as ninth


class ScalingNinthTests(unittest.TestCase):
    def setUp(self):
        self.table = np.zeros((9, 4, 3, 18, 2, 4), dtype=bool)
        self.draws = (np.eye(18), np.full((3, 18), 1/18))
        self.hours = [4.] + [2.]*7 + [1.]

    def compare(self):
        return ninth.compare(self.table, self.draws, ninth._clocks(self.hours))

    def test_same_ages_and_cost_on_both_shuffles(self):
        for course in range(9):
            for t in range(3):
                self.table[course, :, t, :2*course+t, 0, 0] = True
        row = self.compare()['hard']
        self.assertEqual((row['wins'], row['games'], row['control_games']), ([64, 68, 72], 72, 36))
        raw = row['raw']
        for name in ('odd', 'even', 'handoffs'):
            self.assertAlmostEqual(raw[name]['family'][0], 100*7/9, places=4)
            self.assertAlmostEqual(raw['pp_per_training_gpu_hour'][name], 100/18)
        self.assertEqual(raw['odd_minus_even']['cell'], [0., 0., 0.])
        self.assertAlmostEqual(raw['pp_per_training_gpu_hour']['all_nine'], 100/19)
        self.assertEqual(raw['last_redraw']['family'][0], 0.)

    def test_matched_gains_keep_all_reassessments_at_fixed_weights_separate(self):
        self.table[:, :, -1, :9, 0, 0] = True
        row = self.compare()['hard']['raw']
        # Half of the grid gains a win and loses it on every redraw.
        self.assertEqual(row['matched']['family'][0], 450.)
        self.assertEqual(row['redraws']['family'][0], -400.)
        self.assertEqual(row['direct']['family'][0], 50.)

    def test_odd_courses_and_same_seat_controls_cannot_leak_into_even_trend(self):
        # Only course nine has an easier draw. Its start is a reassessment of end eight.
        self.table[-1, :, :, :, :, 1:] = True
        row = self.compare()['transfer']
        self.assertEqual((row['control_wins'], row['control_games']), (108, 108))
        self.assertGreater(row['raw']['odd']['family'][0], 0.)
        self.assertEqual(row['raw']['even']['family'][0], 0.)
        self.assertEqual(row['vs_control']['odd']['family'][0], 0.)
        self.assertEqual(row['raw']['last_redraw']['cell'][0], 100.)
        self.assertEqual(row['raw']['latest']['cell'][0], 0.)
        # A final score cannot enter either handoff fit.
        self.table[-1, :, -1, :, 0, 1:] = False
        after = self.compare()['transfer']['raw']
        self.assertEqual(after['odd'], row['raw']['odd'])
        self.assertEqual(after['latest']['cell'][0], -100.)

    def test_restarted_clock_keeps_strength_and_rejects_incomplete_or_changed_controls(self):
        self.hours[-1] = None
        self.table[-1, 0, -1, :, 0, 0] = True
        raw = self.compare()['hard']['raw']
        self.assertEqual(raw['latest']['cell'][0], 25.)
        self.assertIsNone(raw['pp_per_training_gpu_hour']['all_nine'])
        self.assertIsNone(raw['pp_per_training_gpu_hour']['latest'])
        self.assertEqual(raw['pp_per_training_gpu_hour']['handoffs'], 0.)
        with self.assertRaisesRegex(ValueError, 'nine-course'):
            ninth.compare(self.table[:8], self.draws, {})
        self.table[-1, 0, :, 0, 1, 0] = True
        with self.assertRaisesRegex(ValueError, 'reference'):
            self.compare()

    def test_pinned_ascent_scope(self):
        field = ninth.panels.study(ascent=True)
        attempt = ninth._attempt(field)
        self.assertEqual(attempt.name, 'attempt-ae94b264b53d441b880c767c16e02c5e')
        with self.assertRaisesRegex(ValueError, 'attempt'):
            ninth._terminal(field, attempt.with_name('other'), {}, {})
        with self.assertRaisesRegex(ValueError, 'independent'):
            ninth._reader('1'*64, '2'*64, '1'*64)


if __name__ == '__main__':
    unittest.main()
