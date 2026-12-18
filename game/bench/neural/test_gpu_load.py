"""Local telemetry protocol checks. No GPU, container or installed nvidia-smi required."""
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gpu_load as load


def output(a, b):
    return subprocess.CompletedProcess([], 0, stdout=(
        f'1, GPU-b, RTX B, {b}, 80, 1500, 24000, N/A, 300, 60\n'
        '2, GPU-extra, Other, 99, 80, 900, 8000, 55, 120, 40\n'
        f'0, GPU-a, RTX A, {a}, 60, 2000, 24000, 250, 450, 50\n'))


class LoadTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.file = self.root / 'load.jsonl'
        self.ready = self.root / 'ready'
        self.stop = self.root / 'stop'
        self.flags = [self.root / 'A', self.root / 'B']

    def test_common_window_ignores_tail_failed_samples_and_busy_transitions(self):
        self.flags[0].touch()
        clock = [0.]
        readings = iter([(5, 4), (100, 89), (80, 99), None, (99, 91), (70, 88), (1, 1)])

        def query(cmd, **kwargs):
            self.assertEqual(cmd[0], 'nvidia-smi')
            index = int(clock[0] / 2)
            self.assertEqual(self.ready.exists(), index > 0)
            pair = next(readings)
            if index == 0:
                self.flags[1].touch()  # Starts in the middle of the query.
            if index == 5:
                self.flags[0].unlink()  # Ends in the middle of the query.
            if index == 6:
                self.stop.touch()
            if pair is None:
                raise subprocess.TimeoutExpired('nvidia-smi', 1.)
            return output(*pair)

        def counters(_):
            t = int(clock[0])
            return dict(usage_usec=2_500_000*t, nr_periods=10*t, nr_throttled=t,
                        throttled_usec=100_000*t, memory_mib=100+t)

        with patch.object(load, '_groups', return_value={}), patch.object(load, '_container', counters), \
                patch.object(load.subprocess, 'run', side_effect=query), \
                patch.object(load.time, 'monotonic', side_effect=lambda: clock[0]), \
                patch.object(load.time, 'sleep', side_effect=lambda delay: clock.__setitem__(0, clock[0]+delay)):
            load.sample(self.file, ready=self.ready, stop=self.stop, busy_flags=self.flags)
        result = load.summary(self.file)
        self.assertEqual(result['end'], 'stop')
        self.assertEqual(result['samples'], 6)
        self.assertEqual(result['errors'], 1)
        self.assertNotIn('GPU-extra', self.file.read_text())
        pair = result['overlap']
        self.assertEqual(pair['samples'], 3)
        self.assertEqual(pair['sampled_s'], 2.)  # No CPU delta across the missing poll.
        self.assertEqual(pair['both_ge80_fraction'], 1.)
        self.assertAlmostEqual(pair['both_ge90_fraction'], 1/3)
        self.assertEqual(pair['gpu']['0']['util_pct']['mean'], 93.)
        self.assertEqual(pair['gpu']['1']['util_pct']['peak'], 99.)
        self.assertIsNone(pair['gpu']['1']['power_w'])
        self.assertEqual(pair['container']['mean_cpu_cores'], 2.5)
        self.assertAlmostEqual(pair['container']['throttled_period_fraction'], .1)
        self.assertAlmostEqual(pair['container']['throttled_s'], .2)
        self.assertEqual(pair['container']['memory_mib']['peak'], 108)

    def test_invalid_or_duplicate_assignment_never_signals_ready(self):
        with patch.object(load.subprocess, 'run', return_value=output(50, 55)):
            with self.assertRaisesRegex(ValueError, 'two distinct visible'):
                load.sample(self.file, devices='0,GPU-a', ready=self.ready)
        self.assertFalse(self.ready.exists())
        self.assertEqual(load.summary(self.file)['samples'], 0)
        with self.assertRaises(FileExistsError):
            load.sample(self.file)
        with self.assertRaises(ValueError):
            load.sample(self.file, max_seconds=float('nan'))

    def test_deadline_and_ungated_partial_log(self):
        with patch.object(load, '_groups', return_value={}), \
                patch.object(load.subprocess, 'run', return_value=output(0, 99)):
            load.sample(self.file, devices='GPU-a,GPU-b', max_seconds=.05)
        self.assertEqual(load.summary(self.file)['end'], 'deadline')
        lines = self.file.read_text().splitlines()
        self.file.write_text('\n'.join(lines[:-1]) + '\n{"partial"')
        result = load.summary(self.file)
        self.assertEqual(result['samples'], 1)
        self.assertIsNone(result['overlap'])
        self.assertIsNone(result['end'])
        self.assertIsNone(result['all']['container']['mean_cpu_cores'])
        json.dumps(result, allow_nan=False)

    def test_v2_nested_container_and_split_v1_counters(self):
        group = self.root / 'worker'
        group.mkdir()
        (group / 'cpu.stat').write_text('usage_usec 95000\nnr_throttled 1\nthrottled_usec 2000\n')
        (group / 'cpu.max').write_text('250000 100000')
        (group / 'memory.current').write_text('2097152')
        (group / 'memory.max').write_text('max')
        proc = {'cgroup': '0::/worker', 'mountinfo': f'1 2 0:55 / {self.root} rw - cgroup2 cgroup rw'}
        with patch.object(load, '_read', side_effect=lambda p: proc[p.name]):
            dirs = load._groups()
        self.assertEqual(load._container(dirs), dict(usage_usec=95000, nr_throttled=1,
                                                   throttled_usec=2000, quota_cores=2.5, memory_mib=2))
        (group / 'cpu.stat').write_text('throttled_time 7000000\nnr_periods 20')
        (self.root / 'cpuacct.usage').write_text('4000000000')
        (self.root / 'memory.usage_in_bytes').write_text('4194304')
        self.assertEqual(load._container(dict(cpu=group, cpuacct=self.root, memory=self.root)),
                         dict(usage_usec=4_000_000, nr_periods=20, throttled_usec=7000,
                              quota_cores=2.5, memory_mib=4))
