"""Ensure each timed workload is charged to its own GPU and excludes preparation."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import streams_report as reader
import test_stream_results as example


def fixtures():
    header = dict(devices=['gpu-a','gpu-b'], start_unix=10000.)
    with patch.object(example.results.fixture, 'tape', example.tape):
        devices = example.devices(None)
    wrappers = {}
    for slot, records in devices.items():
        wrappers[slot] = []
        for i, data in enumerate(records):
            offset = i*260.
            for job in (data['learner'], data['actor']):
                for s in [*job['trials'], job['warmup'], *([job['input']] if 'input' in job else [])]:
                    s['start'] += offset
                    s['end'] += offset
            wrappers[slot].append(dict(trial=data, slot=slot, start=offset, end=offset+250.,
                                       unix_start=10000.+offset, unix_end=10250.+offset))
    # The first 100s of each block are setup. Make these immediately visible in a bad average.
    ticks = [dict(t=t, gpu={k: dict(util_pct=99 if t%260 < 100 else 47+j, power_w=127.)
                            for j, k in enumerate(header['devices'])}) for t in range(0,1040,2)]
    return header, ticks, wrappers


class StreamDeployment(unittest.TestCase):
    def test_distinct_devices_and_no_setup_leak(self):
        a, ticks, runs = fixtures()
        out = reader.activity(a, ticks, runs)
        self.assertEqual(out['concurrent_span_s'], 1030.)
        for i, d in enumerate(out['devices']):
            self.assertEqual(len(d['groups']), 4)
            self.assertEqual({g['activity_pct'] for g in d['groups']}, {47.+i})

    def test_reject_changed_clocks_or_misattributed_trials(self):
        a, ticks, runs = fixtures()
        for change in [dict(start=0), dict(unix_end=11000.), dict(slot=1), dict(end=261., unix_end=10261.)]:
            wrong = deepcopy(runs)
            wrong[0][1].update(change)
            with self.assertRaises(ValueError):
                reader.activity(a, ticks, wrong)
        with self.assertRaisesRegex(ValueError, 'Missing interior'):
            reader.activity(a, [ticks[0], ticks[-1]], runs)


if __name__ == '__main__':
    unittest.main()
