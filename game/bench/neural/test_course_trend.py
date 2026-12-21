import unittest

import numpy as np

from course_trend import slope, trend


class TrajectoryTest(unittest.TestCase):
    def setUp(self):
        self.table = np.zeros((4, 4, 3, 8, 2, 4), dtype=bool)
        self.draws = (np.eye(8), np.eye(8))

    def test_shared_endpoints_have_the_same_age(self):
        x = np.array([2*k+t for k in range(4) for t in range(3)])
        w = slope(x)
        for j in (3, 6, 9):
            self.assertEqual(w[j-1], w[j])
        self.assertAlmostEqual(w@(5+3*x), 24.)
        for k in range(4):
            for t in range(3):
                self.table[k, 1:3, t, :2*k+t, 0, 1:] = True
        report = trend(self.table, self.draws)
        transfer = report['transfer']
        self.assertEqual(transfer['fitted_pp']['cell'][0], 50.)
        self.assertEqual(transfer['paired_pp']['cell'][0], 50.)
        self.assertEqual(transfer['faster_minus_slower_pp']['cell'][0], 100.)
        self.assertEqual(report['hard']['fitted_pp']['cell'][0], 0.)

    def test_new_deals_can_move_endpoints_without_paired_progress(self):
        self.table[2:, :, :, :4, 0, 0] = True
        hard = trend(self.table, self.draws)['hard']
        self.assertEqual(hard['redraw_pp'], [0., 50., 0.])
        self.assertEqual(hard['endpoint_pp']['cell'][0], 50.)
        self.assertEqual(hard['paired_pp']['cell'][0], 0.)

    def test_reject_unpaired_controls(self):
        self.table[2, 1, :, 0, 1, 1] = True
        with self.assertRaisesRegex(ValueError, 'Control mismatch'):
            trend(self.table, self.draws)


if __name__ == '__main__':
    unittest.main()
