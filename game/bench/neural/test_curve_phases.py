"""Place both duplex waits in the native timers that enclose them."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_phases
import duplex_clock
from test_duplex_clock import fixture


def example():
    clock, files, runs = fixture()
    for key, raw in files.items():
        marker = json.loads(raw)
        marker['log'][:0] = [
            dict(verified=432, native_s=6.5, recovery_s=.5, audit_s=1.),
            dict(games=432, iteration=int(key.split('/')[1][:4]), decisions=5000),
            dict(ppo=dict(choices=5000)), dict(ppo=dict(choices=5000)),
        ]
        files[key] = json.dumps(marker).encode()
    return clock, files, duplex_clock.verify(clock, files, runs)


class CurvePhases(unittest.TestCase):
    def test_waits_and_overlap_are_counted_once(self):
        clock, files, totals = example()
        rows = list(curve_phases.measurements(clock, files))
        initial, later = rows[:2]
        self.assertEqual(initial['rollout_ex_wait'], 8)
        self.assertEqual(initial['staging_ex_wait'], 2)
        self.assertEqual(later['native_ex_wait'], 6)
        self.assertEqual(later['rollout_ex_wait'], 7.5)
        self.assertEqual(later['staging_ex_wait'], 1.9)
        self.assertEqual((later['after_gate_low'], later['after_gate_high']), (0., 1.))
        pooled = curve_phases.summarize([totals, totals], rows*2)
        self.assertEqual(pooled['partition_s'], dict(collector_only=30., learner_only=30., both=98., outside=26.))
        self.assertEqual(pooled['gpu_seconds'], 184.)
        self.assertEqual(pooled['mean_s_per_update']['ppo'], 4.)
        self.assertEqual(pooled['waits_over_50ms'], dict(rollout_wait=14, learner_wait=14))

    def test_refuse_inconsistent_inner_clock_or_dropped_pass(self):
        for bad_clock in (False, True):
            clock, files, _ = example()
            path = 'lane1/0000.ready.json'
            marker = json.loads(files[path])
            if bad_clock:
                marker['log'][0]['native_s'] = .1  # Cannot include a 0.5 s gate wait.
            else:
                marker['log'].pop(2)
            files[path] = json.dumps(marker).encode()
            with self.assertRaises(ValueError):
                list(curve_phases.measurements(clock, files))


if __name__ == '__main__':
    unittest.main()
