"""E1354. Equal-budget trends, shared deals, paired differences and training clocks."""
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scaling_tenth as tenth


class ScalingTenthTests(unittest.TestCase):
    def setUp(self):
        self.table = np.zeros((10, 4, 3, 20, 2, 4), dtype=bool)
        self.draws = (np.eye(20), np.full((3, 20), 1/20))
        self.hours = [1.]*5 + [2.]*5

    def compare(self):
        return tenth.compare(self.table, self.draws, tenth._clocks(self.hours))

    def test_equal_gains_at_different_costs_then_stalled_progress(self):
        for course in range(10):
            for age in range(3):
                self.table[course, :, age, :2*course+age, 0, 0] = True
        item = self.compare()['hard']
        self.assertEqual((item['wins'], item['games'], item['control_games']), ([72, 76, 80], 80, 40))
        raw = item['raw']
        self.assertEqual(raw['first_five']['family'][0], 50.)
        self.assertEqual(raw['next_five']['family'][0], 50.)
        self.assertEqual(raw['all_ten']['family'][0], 100.)
        self.assertEqual(raw['fit_difference']['family'][0], 0.)
        self.assertEqual(raw['pp_per_100k_games']['difference']['family'][0], 0.)
        self.assertAlmostEqual(raw['pp_per_100k_games']['all_ten']['family'][0], 100*100_000/1_036_800, places=4)
        rate = raw['pp_per_training_gpu_hour']
        self.assertEqual(rate['first_five']['family'][0], 10.)
        self.assertEqual(rate['next_five']['family'][0], 5.)
        self.assertEqual(rate['difference']['family'][0], -5.)
        self.assertAlmostEqual(rate['all_ten']['family'][0], 100/15, places=4)
        self.table[5:] = self.table[4, :, -1:]
        stalled = self.compare()['hard']['raw']
        self.assertEqual(stalled['next_five']['family'], [0., 0., 0.])
        self.assertEqual(stalled['fit_difference']['family'][0], -50.)
        self.assertEqual(stalled['matched_difference']['family'][0], -50.)
        self.assertAlmostEqual(stalled['pp_per_100k_games']['difference']['family'][0],
                               -50*100_000/518_400, places=4)

    def test_same_learner_and_registration_stay_paired_across_halves(self):
        # Each half's gain depends strongly on the deck. The paired change is exactly zero.
        self.table[[4, 9], 0, 2, :10, 0, 0] = True
        raw = self.compare()['hard']['raw']
        self.assertGreater(raw['next_five']['cell'][2], raw['next_five']['cell'][1])
        self.assertEqual(raw['fit_difference']['cell'], [0., 0., 0.])
        self.assertEqual(raw['matched_difference']['cell'], [0., 0., 0.])
        self.assertEqual(raw['redraws']['cell'][0], -12.5)
        self.assertEqual(raw['direct']['family'][0], 12.5)
        # Opposing learner changes cancel in aggregate but remain visible individually.
        self.table[9, :2] = self.table[9, 1::-1]
        changed = self.compare()['hard']['raw']
        delta = changed['by_learner']['fit_difference']
        self.assertLess(delta[0], 0.)
        self.assertAlmostEqual(delta[0], -delta[1])
        self.assertEqual(changed['fit_difference']['cell'], [0., 0., 0.])

    def test_shared_control_absorbs_a_late_redraw_and_counts_once(self):
        self.table[-1, :2, :, :10, :, 1:] = True
        item = self.compare()['transfer']
        self.assertEqual((item['control_wins'], item['control_games']), (30, 120))
        self.assertGreater(item['raw']['fit_difference']['family'][0], 0.)
        self.assertEqual(item['raw']['all_matched']['cell'], [0., 0., 0.])
        self.assertEqual(item['vs_control']['fit_difference']['cell'], [0., 0., 0.])
        self.assertEqual(item['raw']['redraws']['cell'], [25., 0., 50.])
        self.table[9, 1, :, 0, 1, 2] = False
        with self.assertRaisesRegex(ValueError, 'shared reference'):
            self.compare()

    def test_interrupted_clocks_only_invalidate_affected_hourly_rates(self):
        self.hours[6] = None
        result = self.compare()
        json.dumps(result, sort_keys=True, allow_nan=False)
        row = result['hard']['raw']
        rate = row['pp_per_training_gpu_hour']
        self.assertEqual(rate['first_five']['cell'], [0., 0., 0.])
        for key in ('next_five', 'all_ten', 'difference'):
            self.assertIsNone(rate[key])
            self.assertEqual(row['pp_per_100k_games'][key]['family'][0], 0.)
        self.hours[6] = np.nan
        with self.assertRaisesRegex(ValueError, 'training hours'):
            self.compare()
        with self.assertRaisesRegex(ValueError, 'ten-course'):
            tenth.compare(self.table[:-1], self.draws, {})

    def test_historical_reader_excludes_summit_and_terminal_needs_independent_pins(self):
        field = tenth.panels.study(summit=True)
        attempt = tenth._attempt(field)
        self.assertEqual(attempt.name, 'attempt-0d512518df674c38b8f286a558c5c223')
        with self.assertRaisesRegex(ValueError, 'historical field'):
            tenth._reader()(field, 'a'*64)
        with self.assertRaisesRegex(ValueError, 'attempt'):
            tenth._terminal(field, attempt.with_name('other'), {}, {})
        with self.assertRaisesRegex(ValueError, 'independent Summit'):
            tenth._reader(dict(report='1'*64, end='2'*64, outcomes='1'*64))


if __name__ == '__main__':
    unittest.main()
