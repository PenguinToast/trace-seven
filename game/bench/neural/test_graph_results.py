"""Verify graph fallbacks, repeat order and exact replay evidence."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import graph_results as report


def example():
    schedule = dict(full=1024, widths=report.WIDTHS, selected=[16, 8], steps=4352,
                    updates=6, tails=2, action_slots=60000, readout_hits=3, readout_slots=40960)
    rows = [None]*5 + [dict(plan=schedule, planning_s=.02, fit='pinned', backend='cuda')]
    metrics = [dict(padding=dict(steps=dict(allocated=2176), board=dict(allocated=250000),
                                 actions=dict(allocated=30000))) for _ in range(2)]
    stages = dict(
        middle=dict(calls=6, hits=4, tails=2, misses=0, hit_slots=32768, captures=1),
        readout=dict(calls=6, hits=3, tails=2, misses=1, hit_slots=40960, captures=2),
        cast=dict(pairs=6, frames=4352, elements=560000*192, max_saved_bytes=16*1024*1024))
    key = report.index.fingerprint(['e'*64, metrics])
    for trial, ppo in enumerate([60., 17., 15.]):
        for name in (reversed(report.ARMS) if trial == 1 else report.ARMS):
            hits = ('middle', 'readout') if name == 'both' else () if name == 'padding' else (name,)
            rows.append(dict(arm=name, trial=trial, exact=True, parameter_sha256='a'*64,
                             optimizer_sha256='b'*64, probe_sha256='c'*64, state_sha256='e'*64,
                             stages={k: deepcopy(stages[k]) for k in hits}, metrics=metrics,
                             peak_mib=7500, setup_s=2., ppo_s=ppo, total_s=ppo+2))
    for name in report.ARMS:
        rows.append(dict(summary=name, exact=True, repeats=2, median_setup_s=2.,
                         median_ppo_s=16., median_total_s=18., estimated_s_per_round_if_reused_four_times=16.5))
    return rows, key


def read(rows, key):
    with patch.object(report.index, 'capture', return_value=dict(matches_moves_capture=True)), \
            patch.object(report.index, 'MOVES', [(None, key)]):
        return report.benchmark(rows, 0, 'f'*64)


class GraphResults(unittest.TestCase):
    def test_separate_setup_cold_and_short_fallback(self):
        data = read(*example())
        both = data['arms']['both']
        self.assertEqual(both['stages']['readout']['misses'], 1)
        self.assertEqual(both['warm_ppo_s'], [17., 15.])
        self.assertEqual(both['median_total_s'], 18.)

    def test_reject_undercoverage_drift_and_reordered_warm_pair(self):
        for index, key, value in [(7, 'pairs', 5), (9, 'tails', 1), (10, 'captures', 1)]:
            rows, digest = example()
            stage = 'cast' if index == 7 else 'readout'
            rows[index]['stages'][stage][key] = value
            with self.assertRaises(ValueError):
                read(rows, digest)
        for index, key, value in [(15, 'arm', 'cast'), (14, 'probe_sha256', '0'*64),
                                  (7, 'state_sha256', '1'*64), (11, 'total_s', 1.), (-1, 'median_ppo_s', 60.)]:
            rows, digest = example()
            rows[index][key] = value
            with self.assertRaises(ValueError):
                read(rows, digest)
