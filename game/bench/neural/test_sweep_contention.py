"""Preserve paired pass timing and conservative actor coverage."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sweep_contention as sweeps
from test_curve_contention import fixture


class SweepTest(unittest.TestCase):
    def test_native_overlap_is_with_the_next_lane_and_excludes_gate_wait(self):
        clock, files = fixture()
        groups = sweeps.split(clock, files, [])
        self.assertEqual([len(groups[k]) for k in ('initial', 'steady', 'drained')], [2, 5, 1])
        # Actor 1 starts at 1013. PPO 0 starts between 1012 and 1013.
        # Both sweeps last two seconds. The next native timer ends in
        # [1018, 1019], so its earliest end still covers all of sweep two.
        a, b = groups['initial'][0]
        self.assertEqual((a['minimum_native_s'], a['maximum_native_s']), (1., 2.))
        self.assertEqual((b['minimum_native_s'], b['maximum_native_s']), (2., 2.))
        for p in groups['drained'][0]:
            self.assertEqual((p['minimum_native_s'], p['maximum_native_s']), (0., 0.))
        self.assertEqual(sweeps.compare(groups['steady'])['observed'], 0)

    def test_timestamp_uncertainty_and_equal_weight_for_each_observed_pair(self):
        row = dict(learning=10., phases=dict(after_gate_low=0., after_gate_high=1.,
                                             sweep1=6., sweep2=9.),
                   passes=[dict(board=100, actions=20), dict(board=130, actions=20)])
        def observe(values):
            return sweeps.pair(row, None, [(t, dict(util_pct=v, power_w=2*v)) for t, v in values])

        # Only [12,15) and [18,24) are one second inside every placement.
        a = observe([(11.99, 99), (12, 50), (14, 70), (15, 99), (18, 20), (24, 99)])
        b = observe([(13, 20), (18, 40), (20, 60), (22, 80)])
        data = sweeps.compare([a, b, observe([(13, 99)])])
        self.assertEqual((data['updates'], data['observed'], data['second_slower']), (3, 2, 3))
        self.assertEqual((data['first']['samples'], data['second']['samples']), (3, 4))
        self.assertEqual((data['first']['util_pct'], data['second']['power_w']), (40, 80))
        self.assertEqual(data['time_per_slot_ratio'], 1.2)


if __name__ == '__main__':
    unittest.main()
