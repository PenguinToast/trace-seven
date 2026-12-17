"""Scheduling must never substitute or reorder a deal's recorded choices."""
from contextlib import contextmanager
import hashlib
from io import BytesIO
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

from ceiling import Frames
from model import Policy
from native import Driver, END, HEADER, POLICY_MAGIC, ROW
from native_forward import Forward
from native_queue import Deal, Ranges, WidthSample, canonical, differences, dispatch, execute, plan_queues
from test_native_forward import SPEC, request


class NativeQueueTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        cls.model = Policy(SPEC, width=16, depth=1).eval()

    def test_nvtx_counts_only_warm_frames_and_closes_a_failed_replay(self):
        events = []
        api = SimpleNamespace(range_push=lambda name: events.append((name, i)),
                              range_pop=lambda: events.append(('pop', i)))
        ranges = Ranges((6, 21, 45), api, lambda: events.append(('wait', i)))
        for i in range(1, 49):
            ranges.step()
        self.assertTrue(ranges.active)
        ranges.close()
        ranges.close()
        self.assertEqual([e for e in events if e[0] != 'wait'],
                         [('trace7-play-0', 6), ('pop', 14), ('trace7-play-1', 21), ('pop', 29),
                          ('trace7-play-2', 45), ('pop', 48)])
        self.assertEqual(events[::2], [('wait', n) for n in (6, 14, 21, 29, 45, 48)])

    def test_ceiling_represents_full_and_drain_frames_and_weights_total_elapsed_time(self):
        # The sample is necessarily unbalanced, whereas the actual replay
        # has exactly half thin frames. Both rates should be recoverable.
        sizes = [9]*5 + [1]*5
        sample = WidthSample(Frames(self.model, None, count=3), sizes)
        self.assertEqual(sample.indices, WidthSample(Frames(self.model, None, count=3), sizes).indices)
        self.assertEqual(len(sample.indices), 3)
        self.assertEqual({sizes[i] for i in sample.indices}, {1, 9})
        for n in sizes:
            sample.observe([request(j, 'runner', 3, 2) for j in range(n)])
        with patch('ceiling._time', return_value=[250., 750.]):
            report = sample.measure(2)
        self.assertEqual(report['sampled_indices'], sorted(sample.indices))
        self.assertEqual((report['seen_frames'], report['seen_rows'], report['mean_rows']), (10, 50, 5))
        rows = sum(sizes[i] for i in sample.indices)
        self.assertEqual((report['frames'], report['rows'], report['sample_mean_rows']), (3, rows, rows/3))
        self.assertEqual(report['rows_s'], rows*2)
        self.assertEqual(report['estimated_rows_s'], 30.)
        json.dumps(report, allow_nan=False)

    def test_ceiling_requires_exact_dispatch_and_keeps_short_replays_intact(self):
        sample = WidthSample(Frames(self.model, None, count=10), [1, 2])
        self.assertEqual(sample.indices, {0, 1})
        with self.assertRaisesRegex(ValueError, 'width'):
            sample.observe([None, None])
        sample.observe([request(0, 'corp', 2, 2)])
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            sample.measure(1)

    def test_dense_retires_both_seats_without_evicting_the_other_cohort(self):
        # Both refill once. B continues with a different payload after A
        # closes, so the pending frame must drain before the next receive.
        streams, evidence = {}, []
        for start in (0, 2):
            stream = bytearray()
            for i, seats in enumerate([('corp', 'runner'), ('runner',)*(start+1)]):
                digest = hashlib.sha256()
                for j, seat in enumerate(seats):
                    row = request(start+i, seat, 3+start, 2+j)['row']
                    done = int(i == 1 and j == 0)
                    body = END.pack(0, 0, 2) + bytes(4) if done else b''
                    body += ROW.pack(i, len(row)//2) + row
                    stream += HEADER.pack(POLICY_MAGIC + 15, len(body), 1, done) + body
                    digest.update(len(row).to_bytes(4, 'little') + row + bytes(4))
                evidence.append(dict(deal=i, winner='corp', steps=len(seats), passes=0, digest=digest.hexdigest()))
            stream += HEADER.pack(POLICY_MAGIC + 15, END.size + 4, 0, 1) + END.pack(1, 0, start+1) + bytes(4)
            streams[start] = stream

        @contextmanager
        def actor(exe, job, threads):
            sim = Driver(SimpleNamespace(stdout=BytesIO(streams[job.begin]), stdin=BytesIO()),
                         [dict(corp='net', runner='net')]*2, 1, forced_passes=True,
                         shadow=True, live_ice=True, subroutines=True, captions=True)
            sim.monitor = sim.cpu = None
            yield sim

        deals = [Deal(str(i), [], [0]*e['steps'], e) for i, e in enumerate(evidence)]
        dense = Forward(self.model, None, len(deals))
        packed = Forward(self.model, None, len(deals), optimized=True)
        before = []
        run = dense.run

        def inspect(batch):
            before.append(set(dense._memory))
            return run(batch)

        with tempfile.TemporaryDirectory() as d, patch('native_queue.actor', actor), patch.object(dense, 'run', inspect):
            queues = plan_queues(Path(d), deals, 2, 1)
            a, _ = execute(queues, '', 2, 2, dense)
            b, _ = execute(queues, '', 2, 2, packed)
            piped = Forward(self.model, None, len(deals), optimized=True)
            c, _ = execute(queues, '', 2, 2, piped, pipeline=True)
            self.assertEqual({k: b[k] for k in ('dispatch','scores','scores_bytes','upload_bytes')},
                             {k: c[k] for k in ('dispatch','scores','scores_bytes','upload_bytes')})
            self.assertGreater(c['submit_s'], 0)
        self.assertEqual(before[-4:], [{4, 5}, {3}, {7}, {7}])
        self.assertFalse(dense._memory)
        self.assertEqual(a['scores'], b['scores'])

    def test_profile_frames_follow_cohort_retirement_and_sample_the_first_drain(self):
        from native_queue import profile_windows, cohort_sizes
        def wave(*lengths):
            return SimpleNamespace(width=2, deals=[SimpleNamespace(choices=[0]*n) for n in lengths])
        queues = [wave(4, 1), wave(2, 2), wave(1, 2)]
        self.assertEqual(cohort_sizes(queues, 2), [2, 2, 1, 2, 1, 1, 2, 1])
        sizes = [384]*15 + [140]*25 + [32]*8 + [5]*70 + [384]*22
        self.assertEqual(profile_windows(sizes, True), (6, 23, 40))
        self.assertEqual(profile_windows(sizes, False), (6,))
        self.assertRaises(ValueError, profile_windows, [16]*26, True)
        self.assertRaises(ValueError, profile_windows, [16]*13, False)

    def test_simultaneous_refills_and_final_long_game(self):
        self.assertEqual(dispatch([2, 2, 1, 5, 1], 2), [2, 2, 2, 2, 1, 1, 1])
        self.assertEqual(dispatch([3, 1, 4], 8), [3, 2, 2, 1])
        self.assertEqual(dispatch([1, 1, 1, 1], 1), [1, 1, 1, 1])
        with self.assertRaises(ValueError):
            dispatch([2, 0, 4], 2)

    def test_queues_preserve_registration_and_original_ordinal_through_round_boundaries(self):
        deals = [Deal(f'train/{i//3}/{i%3}', [i, i+1], [0], {}) for i in range(6)]
        with tempfile.TemporaryDirectory() as d:
            jobs = plan_queues(Path(d), deals, 2, 32)
            self.assertEqual([j.begin for j in jobs], [0, 2, 4])
            self.assertEqual(json.loads(jobs[1].seeds.read_bytes()), ['train/0/2', 'train/1/0'])
            for job in jobs:
                plan = json.loads(job.workload.read_bytes())
                self.assertEqual((plan['games'], plan['parallel']), (2, 2))
                self.assertEqual(plan['pairs'], [d.pair for d in deals[job.begin:job.begin+2]])
            with self.assertRaises(ValueError):
                plan_queues(Path(d), deals, 4, 2)

    def test_digest_ignores_batch_padding_and_dispatch_but_detects_prediction_changes(self):
        x = np.array([[1., 2., .4], [3., -np.inf, -.1], [-1., 0., .2]], dtype=np.float32)
        a = canonical([(np.arange(3), [2, 1, 2], x)], 3)
        batches = [(np.array([1]), [1], x[1:2, ::2]), (np.array([2, 0]), [2, 2], x[[2, 0]])]
        b = canonical(batches, 3)
        self.assertTrue(differences(a, b)['exact'])
        batches[1][2][0, 0] = 1.
        delta = differences(a, canonical(batches, 3))
        self.assertEqual(delta['changed'], 1)
        self.assertGreater(delta['mean_tv'], 0.)
        self.assertFalse(delta['exact'])
        x[1, 1] = 0.
        with self.assertRaisesRegex(ValueError, 'menu'):
            canonical([(np.arange(3), [2, 1, 2], x)], 3)
        with self.assertRaisesRegex(ValueError, 'coverage'):
            canonical([batches[0], batches[0], batches[0]], 3)
