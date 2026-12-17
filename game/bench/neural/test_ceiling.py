"""CPU checks of rollout frame sampling, staging and timing boundaries."""
import json
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ceiling import Frames, _distribution, _time
from model import batch_rows
from test_belief_loss import learner, seat


def frame(width, move=0):
    batch = []
    for i in range(width):
        row = seat(i % 2, labels=False).rows[move]
        row[2] = -1
        batch.append(dict(i=i, side='runner' if i % 2 else 'corp', row=bytearray(row.tobytes())))
    return batch


class CeilingTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_samples_whole_frames_by_ordinal_and_owns_the_bytes(self):
        net, _ = learner()
        sampler = Frames(net, None, count=3, seed=17)
        state = random.getstate()
        for i in range(18):
            rows = frame(1+i%4)
            sampler.observe(rows)
            rows[0]['row'].clear()
            rows.clear()
        sampler.observe([])
        self.assertEqual(state, random.getstate())
        report = sampler.measure(repeat=1)
        self.assertEqual(report['sampled_indices'], [7, 10, 11])
        self.assertEqual((report['frames'], report['rows']), (3, 11))
        self.assertEqual((report['seen_frames'], report['seen_rows']), (18, 43))
        self.assertEqual([r['frames'] for r in report['shapes']], [1, 2])
        self.assertEqual([r['shape'] for r in report['shapes']], [[3, 4, 2], [4, 4, 2]])
        json.dumps(report, allow_nan=False)

    def test_timing_runs_gru_on_staged_inputs_and_weights_real_rows_by_total_time(self):
        net, _ = learner()
        net.train()
        sampler = Frames(net, None)
        sampler.observe(frame(3, 1))
        sampler.observe(frame(1))
        visits = []

        def inspect(module, inputs):
            self.assertFalse(net.training)
            self.assertTrue(torch.is_inference_mode_enabled())
            self.assertFalse(inputs[1].any())
            visits.append(len(inputs[0]))

        def clock():
            # Each sample is packed once, before the first measured interval.
            self.assertEqual(pack.call_count, 2)
            self.assertGreaterEqual(len(visits), 2*sampler.warmup)
            return next(times)

        times = iter([1., 1.25, 2., 2.75])
        with net.history.register_forward_pre_hook(inspect), patch('ceiling.batch_rows', wraps=batch_rows) as pack, \
                patch('ceiling.perf_counter', side_effect=clock):
            report = sampler.measure(repeat=2)
        self.assertTrue(net.training)
        self.assertEqual(visits, [3, 1]*(sampler.warmup+2))
        self.assertEqual(report['pass_ms'], [250., 750.])
        self.assertEqual(report['rows_s'], 8.)
        self.assertEqual(report['ms_per_frame'], 250.)
        self.assertEqual(report['graph_frames'], 0)
        self.assertEqual(report['precision'], 'fp32_smoke')

    def test_report_separates_padded_graph_and_actual_dynamic_fallback(self):
        graphs = SimpleNamespace(compact=True, entries={(4, 160, 32): object()}, oom={(16, 192, 64)})
        shapes = [(3, 160, 3), (3, 160, 3), (4, 161, 3), (8, 215, 3)]
        a, b, c = _distribution(shapes, graphs)
        self.assertEqual((a['frames'], a['executed'], a['graph']), (2, [4, 160, 32], True))
        self.assertEqual((b['executed'], b['graph'], b['oom']), ([4, 161, 3], False, True))
        self.assertEqual((c['executed'], c['graph'], c['oom']), ([8, 215, 3], False, False))

    def test_profile_is_one_extra_warm_pass_and_cannot_replace_a_trace(self):
        net, _ = learner()
        sampler = Frames(net, None)
        sampler.observe(frame(2))
        sampler.observe(frame(1))
        with TemporaryDirectory() as tmp, patch('torch.profiler.profile') as profile, \
                patch('torch.profiler.record_function') as mark:
            path = Path(tmp) / 'timeline.json'
            sampler.timeline(path)
            self.assertEqual(profile.call_args.kwargs['activities'], [torch.profiler.ProfilerActivity.CPU])
            self.assertEqual([call.args[0] for call in mark.call_args_list],
                             ['ProfilerStep#0', 'queue.submit', 'queue.submit'])
            profile.return_value.__enter__.return_value.export_chrome_trace.assert_called_once_with(str(path))
            path.write_bytes(b'original')
            with self.assertRaises(FileExistsError):
                sampler.timeline(path)
            self.assertEqual(path.read_bytes(), b'original')

    def test_event_intervals_are_submitted_before_synchronizing(self):
        # Fake CUDA events verify ordering without creating a CUDA context.
        events = []
        stream = SimpleNamespace(synchronize=lambda: events.append('sync'))

        class Event:
            def __init__(self, *, enable_timing):
                assert enable_timing

            def record(self, target):
                assert target is stream
                events.append('mark')

            def elapsed_time(self, other):
                events.append('read')
                return 1.

        with patch('torch.cuda.current_stream', return_value=stream), patch('torch.cuda.Event', Event):
            times = _time(SimpleNamespace(type='cuda'), lambda: events.append('forward'), 2)
        self.assertEqual(times, [1., 1.])
        self.assertEqual(events, ['mark']*4 + ['sync'] + ['mark', 'forward', 'mark']*2 + ['sync', 'read', 'read'])

    def test_rejects_empty_samples_stale_seats_and_labelled_frames(self):
        net, _ = learner()
        sampler = Frames(net, None)
        with self.assertRaises(ValueError):
            sampler.measure()
        for i in (4, 6, 8, -2):  # choice, result, seat, final hidden label
            rows = frame(1)
            rows[0]['row'][i:i+1] = b'\x01'
            with self.assertRaises(ValueError):
                sampler.observe(rows)
        self.assertEqual(sampler.seen, 0)
