import unittest

from panel_overlap_budget import estimate


class OverlapTest(unittest.TestCase):
    def setUp(self):
        self.rows = [dict(start=i, t=i+1, cpu_s=used, host_mib=800)
                     for i, used in enumerate([0]*4 + [9]*4 + [5]*4 + [4]*4 + [8]*4)]
        self.first = [(0, 4), (4, 8), (8, 12), (12, 16), (16, 20)]

    def test_future_work_cannot_use_early_slack(self):
        r = estimate(self.rows, [self.first]*2, 10)
        self.assertEqual(r['waves']['before_midpoint']['slack_s'][10], 40)
        self.assertEqual(r['waves']['midpoints']['cpu_s'], 32)
        self.assertEqual(r['uncovered_core_seconds'][10]['both_uncovered_s'], 28)
        self.assertEqual(r['outer_uncovered_core_seconds'], r['uncovered_core_seconds'])

    def test_parent_carry_and_skew(self):
        second = [(0, 4), (4, 8), (8.1, 11.8), (12, 16), (16, 20)]
        self.rows[3]['cpu_s'] = 10
        r = estimate(self.rows, [self.first, second], 10)
        self.assertEqual(r['waves']['parents']['cpu_s'], 10)
        self.assertEqual(r['waves']['parents']['outer_cpu_s'], 20)
        self.assertEqual(r['outer_uncovered_core_seconds'][6]['cold_uncovered_s'], 2)
        self.assertEqual(r['outer_uncovered_core_seconds'][6]['both_uncovered_s'], 30)

    def test_censored_or_disordered_window(self):
        reversed_groups = [*self.first[:3], *self.first[3:][::-1]]
        for rows, other in [(self.rows[:-1], self.first), (self.rows, reversed_groups),
                            (self.rows[:2]+self.rows[3:], self.first)]:
            with self.assertRaises(ValueError):
                estimate(rows, [self.first, other], 10)
