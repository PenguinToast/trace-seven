"""Check conservative overlap, container deltas and paired phase adjustment."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from submit_contention import samples, windows, within
from test_curve_phases import example


def tick(t, busy):
    return dict(t=t, busy=[True, True], gpu={'a': dict(util_pct=busy), 'b': dict(util_pct=busy+5)},
                container=dict(quota_cores=30, usage_usec=t*12_000_000, nr_periods=t*10, nr_throttled=t))


class SubmitContention(unittest.TestCase):
    def test_intersect_two_devices_and_entire_poll_interval(self):
        clock, files, _ = example()
        a = windows(clock, files, clock['unix_start'])
        b = windows(clock, files, clock['unix_start']-1)
        # First PPO is certain from 13 through 16 on A and 14 through 17 on B.
        # Only 14 to 16 fits both. The final PPO has no simultaneous collector.
        self.assertEqual(len(a), 7)
        self.assertEqual(a[0], (13, 16, 0, 13, 21))
        ticks = [tick(t, 20+i) for i, t in enumerate((12, 14, 16, 18))]
        row, = samples(ticks, ['b', 'a'], [a, b])
        self.assertEqual(row, dict(cores=12, periods=20, throttled=2, gpu=[27, 22],
                                   updates=(0, 0), age_2s=(1, 1), decile=(3, 2)))

    def test_reject_counter_reset_or_missing_poll(self):
        for ticks in ([tick(12, 50), tick(16, 60)], [tick(14, 50), tick(16, 60)]):
            if ticks[0]['t'] == 14:
                ticks[1]['container']['usage_usec'] = 0
            with self.assertRaisesRegex(ValueError, 'cgroup counters'):
                samples(ticks, ['a', 'b'], [[], []])

    def test_joint_age_adjustment_reverses_confounded_trend(self):
        # First collector has the same age throughout. The second distinguishes
        # two groups with opposite offsets, plus a singleton without a peer.
        rows = [dict(cores=x, gpu=[y, y], age_2s=(1, age)) for x, y, age in
                [(10, 80, 0), (11, 81, 0), (26, 40, 1), (27, 41, 1), (30, 20, 2)]]
        self.assertLess(within(rows)['r'], -.9)
        adjusted = within(rows, 'age_2s')
        self.assertEqual((adjusted['intervals'], adjusted['strata']), (4, 2))
        self.assertAlmostEqual(adjusted['r'], 1.)
        self.assertIsNone(within(rows[:1], 'age_2s')['r'])
        self.assertIsNone(within([rows[0], rows[0]])['r'])


if __name__ == '__main__':
    unittest.main()
