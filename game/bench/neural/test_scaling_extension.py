from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scaling_extension import GAMES, compare


class CourseTests(unittest.TestCase):
    def setUp(self):
        self.table = np.zeros((7, 4, 3, 16, 2, 4), dtype=bool)
        self.draws = (np.eye(16), np.eye(16))

    def test_linear_progress_keeps_same_rate_beyond_original_four_courses(self):
        for course in range(7):
            for age in range(3):
                self.table[course, :, age, :2*course+age, 0, 0] = True
        row = compare(self.table, self.draws)['hard']
        self.assertEqual(row['first_four']['cell'][0], 50.)
        self.assertEqual(row['next_three']['cell'][0], 37.5)
        self.assertEqual(row['all_seven']['cell'][0], 87.5)
        self.assertEqual(row['rate_change_per_100k']['cell'][0], 0.)
        self.table[4:, :, :, :, 0, 0] = self.table[3, :, 2:3, :, 0, 0]
        row = compare(self.table, self.draws)['hard']
        self.assertEqual(row['next_three']['cell'][0], 0.)
        self.assertAlmostEqual(row['rate_change_per_100k']['cell'][0], -12.5*100_000/GAMES, places=4)

    def test_deal_shift_shared_with_control(self):
        self.table[5:, :, :, :4, :, 1:] = True
        row = compare(self.table, self.draws)['transfer']
        self.assertGreater(row['next_three']['cell'][0], 0.)
        self.assertEqual(row['recent_vs_control']['cell'][0], 0.)
        self.table[4, 1, 2, 5, 1, 2] = True
        with self.assertRaisesRegex(ValueError, 'Changed shared reference'):
            compare(self.table, self.draws)


if __name__ == '__main__':
    unittest.main()
