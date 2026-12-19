"""Intersection clocks from the two concurrent matched training jobs."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gpu_load
import integrated_activity as activity


class Activity(unittest.TestCase):
    def test_opposite_orders_split_the_common_clock_without_reusing_samples(self):
        header = dict(devices=['a', 'b'], interval=2)
        card = dict.fromkeys(gpu_load.METRICS, 80)
        ticks = [dict(t=t, gpu={'a': card, 'b': card}, container={'usage_usec': t*3_000_000})
                 for t in range(0, 24, 2)]
        windows = [[('stock', 0, 12), ('shared', 14, 24)], [('shared', 2, 8), ('stock', 10, 22)]]
        rows = activity.common(header, ticks, windows)
        self.assertEqual([r['arms'] for r in rows],
                         [['stock', 'shared'], ['stock', 'stock'], ['shared', 'stock']])
        self.assertEqual([r['seconds'] for r in rows], [6, 2, 8])
        self.assertEqual([r['samples'] for r in rows], [3, 1, 4])
        self.assertEqual([r['sampled_s'] for r in rows], [4, 0, 6])
        self.assertEqual([r['container']['mean_cpu_cores'] for r in rows], [3, None, 3])

    def test_gate_boundaries_exclude_wait_and_both_passes_count(self):
        header = dict(devices=['a', 'b'], start_unix=1000)
        samples = [dict(t=t, gpu={'b': dict(util_pct=t, memory_mib=1000+t, power_w=120)})
                   for t in range(24)]
        def phases(lane):
            return [dict(clock=11+2*i+offset, event=event, wait_s=.25 if event == 'rollout' else 0.)
                    for i in range(lane, 8, 2)
                    for event, offset in zip(('rollout', 'collected', 'learning', 'saved'), (0, 2, 2, 4))]
        clock = dict(start=10, end=30, seconds=20, unix_start=1002,
                     runs=[dict(events=phases(i)) for i in (0, 1)])
        timing = dict(epochs_s=[.5, .75], recovery_s=0., audit_s=.25, native_s=.5, credit_s=.1,
                      save_s=.125, staging_s=123.)
        record = dict(slot=1, clock=clock, lanes=[dict(updates=[dict(timing=timing)]*4)]*2)
        metrics = dict(seconds=20, games=3456, games_h=622080, voluntary_s=100, ppo_s=10,
                       overlap_s=14, outside_s=2, rollout_s=16, learning_s=16)
        measured = activity.device_phase(header, samples, 1, record, metrics)
        self.assertEqual(measured['active']['training']['samples'], 20)
        self.assertEqual(measured['active']['both']['active_pct'], 11.5)
        self.assertEqual(measured['peak_mib'], 1021)
        self.assertEqual(measured['per_update']['learner_other_s'], .625)
        self.assertEqual(measured['per_update']['native_s'], .25)
        with self.assertRaisesRegex(ValueError, 'PPO clock'):
            activity.device_phase(header, samples, 1, record, dict(metrics, ppo_s=9))


if __name__ == '__main__':
    unittest.main()
