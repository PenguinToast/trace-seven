"""Clock bounds on measured CPU demand for concurrent training."""
import unittest

from actor_host_capacity import host


class HostCapacityTests(unittest.TestCase):
    def setUp(self):
        self.ticks = [(t//2, dict(t=t, busy=[True, True], container=dict(
            quota_cores=30.72, usage_usec=t*20_000_000, nr_periods=10*t,
            nr_throttled=t, throttled_usec=10_000*t))) for t in range(0, 301, 2)]
        self.windows = ((1, 299), (3, 297))

    def estimate(self, affinity=48):
        return host(dict(affinity_cores=affinity), self.ticks, self.windows, 10_000)

    def test_joint_cost_bracket_and_simultaneous_sensitivity(self):
        result = self.estimate()
        low, high = result['sampling_bounds']
        self.assertEqual(result['capacity_cores'], 30.72)
        self.assertEqual(result['inside']['seconds'], 296)
        self.assertEqual(result['outside']['seconds'], 300)
        self.assertEqual(result['both']['seconds'], 292)
        self.assertEqual(result['steady']['seconds'], 112)
        self.assertAlmostEqual(low['cpu_s_per_game'], .592)
        self.assertAlmostEqual(high['cpu_s_per_game'], .6)
        self.assertAlmostEqual(high['cores_at_goal'], 100/3)
        self.assertAlmostEqual(high['quota_games_h_per_gpu'], 92160)
        self.assertAlmostEqual(high['cut_cpu_per_game_pct'], 7.84)
        self.assertAlmostEqual(self.estimate(24)['sampling_bounds'][1]['quota_games_h_per_gpu'], 72000)

    def test_incomplete_or_inconsistent_measurement(self):
        self.ticks[50][1]['container']['quota_cores'] = 32.
        with self.assertRaisesRegex(ValueError, 'Changed cgroup'):
            self.estimate()
        self.ticks.pop()
        with self.assertRaisesRegex(ValueError, 'Missing endpoint poll'):
            self.estimate()
