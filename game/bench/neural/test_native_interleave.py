"""Reject concurrency and throughput claims without complete matching trials."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from interleave_results import rejected_pair, summarize
from native_interleave import REFERENCE, compare, digest, timeline


def timing(mode):
    begin = 1 if mode == 'serial' else 100
    runs = []
    for slot in (0, 1):
        events = []
        for i in range(4):
            index = i*2 + slot
            start = begin+1 + ((4*slot+i)*7 if mode == 'serial' else index*4)
            for t, event in zip((0, 2, 3, 6), ('rollout', 'collected', 'learning', 'saved')):
                events.append(dict(event=event, clock=start+t, index=index, reserved=1024))
        runs.append(dict(events=events, proof=dict(REFERENCE), peak_mib=7100, slot=slot))
    end = events[-1]['clock'] + 1
    return dict(runs=runs, mode=mode, start=begin, end=end, unix_start=1000+begin, unix_end=1000+end)


class InterleaveTest(unittest.TestCase):
    def setUp(self):
        self.rows = [timing('serial'), timing('overlap'),
                     dict(order='serial-first', cpu_smoke=False, verified=digest(REFERENCE))]

    @patch('interleave_results.phase_load', return_value={})
    def test_counts_process_time_once_and_requires_monitor_coverage(self, interiors):
        self.assertEqual(timeline(self.rows[0])['overlap_s'], 0)
        self.assertEqual(timeline(self.rows[1]), dict(seconds=36, overlap_s=14, rollout_s=16,
                                                     learning_s=24, outside_s=10))
        with patch('interleave_results.slot_load', side_effect=[dict(sampled_s=56), dict(sampled_s=35)]):
            data = summarize(self.rows, 'serial-first', 0, None)
            interiors.assert_called_with(None, self.rows[1], 0, 'events')
            self.assertEqual(data['results']['overlap']['games_h'], 345600)
            self.assertEqual(data['ratio'], 57/36)
        with patch('interleave_results.slot_load', return_value=dict(sampled_s=5)):
            with self.assertRaisesRegex(RuntimeError, 'Incomplete activity'):
                summarize(self.rows, 'serial-first', 0, None)

    def test_reject_concurrent_actors_or_learners_and_failed_memory_handoff(self):
        for event, key, value in [(0, 'clock', 102), (2, 'clock', 106), (3, 'reserved', 10*2**30),
                                  (4, 'index', 1), (5, 'clock', float('nan'))]:
            with self.subTest(event=event), self.assertRaises(RuntimeError):
                row = deepcopy(self.rows[1])
                row['runs'][1]['events'][event][key] = value
                timeline(row)

    def test_diagnostic_keeps_rejection_and_requires_both_reference_hashes(self):
        reference = dict(REFERENCE, complete='b'*64)
        for trial in self.rows[:2]:
            for run in trial['runs']:
                run['proof'] = dict(reference)

        def raw():
            return ('\n'.join(json.dumps(r) for r in self.rows[:2])
                    + '\nTraceback (most recent call last):\n'
                    + 'RuntimeError: Changed teacher-free actions, receipts, epochs or checkpoint\n').encode()

        self.assertEqual(rejected_pair(raw(), 'serial-first', reference), self.rows[:2])
        with self.assertRaises(RuntimeError):
            compare(self.rows[:2], 'serial-first')
        with self.assertRaises(RuntimeError):
            rejected_pair(raw(), 'serial-first', dict(reference, historical='a'*64))
        self.rows[1]['runs'][1]['proof']['complete'] = '0'*64
        with self.assertRaises(RuntimeError):
            rejected_pair(raw(), 'serial-first', reference)

    def test_identical_but_drifted_updates_do_not_pass(self):
        for row in self.rows[:2]:
            for run in row['runs']:
                run['proof']['complete'] = '1'*64
        with self.assertRaisesRegex(RuntimeError, 'checkpoint'):
            compare(self.rows[:2], 'serial-first')
