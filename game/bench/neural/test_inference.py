"""Fixed-shape rollout inference must retain legal options and each seat's memory."""
from contextlib import nullcontext, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inference import bucket, buffers, populate, RolloutGraphs
from model import Policy, schema
from rollout_bench import fingerprint, graph_runs, parse_args, SETTINGS, sweep


def inputs(device, n, board, moves):
    state = torch.zeros(n, 48, dtype=torch.int, device=device)
    pieces = torch.zeros(n, board, 32, dtype=torch.int, device=device)
    pieces[:, :, :2] = 1
    actions = torch.zeros(n, moves, 36, dtype=torch.int, device=device)
    actions[:, :, 0] = torch.arange(1, moves + 1, device=device)
    actions[:, :, 1] = 4
    hidden = torch.randn(n, 32, device=device)
    return state, pieces, actions, hidden


class ReplayTest(unittest.TestCase):
    def test_reuse_masks_stale_actions_and_keeps_large_menus_dynamic(self):
        self.assertIsNone(bucket(1, 50, 65))
        self.assertIsNone(bucket(1, 193, 2))
        self.assertIsNone(bucket(1025, 1, 2))
        for n, size in [(128, 128), (192, 192), (193, 256), (257, 384), (385, 512),
                        (513, 768), (769, 1024), (1024, 1024)]:
            self.assertEqual(bucket(n, 192, 64), size)
        large = inputs('cpu', 15, 45, 22)
        small = inputs('cpu', 3, 4, 2)
        static = buffers(large, bucket(15, 45, 22))
        populate(static, large)
        populate(static, small)
        self.assertFalse(static[1][:, 4:].any())
        self.assertFalse(static[2][:, 2:].any())
        self.assertEqual(static[2][:, :, 1].count_nonzero(1).tolist(), [2]*3 + [1]*13)

    def test_allocation_failure_retries_unpadded_and_skips_only_that_graph(self):
        # The CPU tensors here never reach a real graph or a CUDA device.
        net = Mock()
        net.device.type = 'cuda'
        graph = RolloutGraphs(net, bf16=True)
        batch = inputs('cpu', 2, 3, 4)
        with patch.object(graph, '_capture', side_effect=torch.cuda.OutOfMemoryError()) as capture:
            for _ in range(2):
                self.assertIs(graph(*batch), net.return_value)
            self.assertEqual(capture.call_count, 1)
            self.assertEqual(graph.oom, {16})
            self.assertFalse(graph.entries)
            self.assertEqual(graph.fallback, 2)
            self.assertEqual(net.call_args.args[2].shape, (2, 4, 36))
            graph(*inputs('cpu', 17, 3, 4))
            self.assertEqual(capture.call_count, 2)
            capture.side_effect = RuntimeError('model error')
            with self.assertRaisesRegex(RuntimeError, 'model error'):
                graph(*inputs('cpu', 65, 3, 4))

    @torch.inference_mode()
    def test_replay_reads_updated_weights_and_never_reuses_another_seats_memory(self):
        if not torch.cuda.is_available():
            self.skipTest('CUDA hardware required')
        net = Policy(schema(2), width=32, depth=2).cuda().eval()
        graph = RolloutGraphs(net, bf16=False)
        previous = None
        for n, b, m in [(8, 24, 6), (3, 13, 4), (6, 10, 3), (1, 1, 65)]:
            data = inputs('cuda', n, b, m)
            net.text.weight.mul_(.25)
            net.eval()  # clear the static card table as at a rollout boundary
            got = graph(*data)
            if previous is not None:
                torch.testing.assert_close(previous, saved, atol=0, rtol=0)
            previous = got[-1]
            saved = previous.clone()
            padded = data
            if m <= 64:
                padded = buffers(data, 16)
                populate(padded, data)
            expected = net(*padded)
            torch.testing.assert_close(got[0], expected[0][:n, :m])
            torch.testing.assert_close(got[1], expected[1][:n])
            torch.testing.assert_close(got[-1], expected[-1][:n])
        self.assertEqual((graph.replays, graph.fallback), (3, 1))


class SweepTest(unittest.TestCase):
    files = ['--checkpoint', 'net.pt', '--past', 'past.pt']

    def test_sweep_uses_same_number_of_games_without_clamping_parallelism(self):
        baseline = parse_args(self.files)
        self.assertEqual((baseline.games, baseline.workers, baseline.parallel), (128, 5, 128))
        self.assertFalse(baseline.sweep)
        scheduled = parse_args([*self.files, '--sweep'])
        self.assertEqual(scheduled.games, 1024)
        self.assertEqual(SETTINGS, ((6, 192), (8, 384), (10, 512), (12, 768), (16, 1024)))
        for _, slots in SETTINGS:
            self.assertLessEqual(slots, scheduled.games)
            self.assertEqual(bucket(slots, 192, 64), slots)

    def test_only_multi_option_rows_count_but_forced_history_is_still_verified(self):
        forced = (np.array([10, 1, 0]), 0., .5, np.array([0., 1.]))
        decision = (np.array([10, 3, 1]), -.7, .2, np.array([1., 0.]))
        rows = [[forced, decision]]
        start, learner, useful = fingerprint([{'winner': 'corp'}], rows)
        self.assertEqual((learner, useful), (2, 1))
        forced[-1][0] = .5
        self.assertNotEqual(start, fingerprint([{'winner': 'corp'}], rows)[0])

    def test_separate_graph_processes_require_matching_deals_and_checkpoints(self):
        options = parse_args([*self.files, '--sweep', '--deals', 'fixed'])
        changes = {}

        def worker(command, **kwargs):
            child = parse_args(command[4:])
            self.assertTrue(child.graph_only)
            self.assertEqual((child.games, child.deals), (1024, 'fixed'))
            result = dict(workers=child.workers, parallel=child.parallel, games=child.games,
                          schedule='schedule', checkpoint='net', past='past',
                          warm_learner_decisions_per_second=child.parallel)
            if child.workers != SETTINGS[0][0]:
                result.update(changes)
            process = Mock(stdout=StringIO(json.dumps(dict(setting=result)) + '\n'))
            process.wait.return_value = 0
            return nullcontext(process)

        log = StringIO()
        with patch('rollout_bench.subprocess.Popen', side_effect=worker) as launch, redirect_stdout(log):
            sweep(options)
            ranked = json.loads(log.getvalue().splitlines()[-1])['sweep']
            self.assertEqual(launch.call_count, len(SETTINGS))
            self.assertEqual([(s['workers'], s['parallel']) for s in ranked], list(reversed(SETTINGS)))
            for key in ('schedule', 'checkpoint', 'past'):
                changes = {key: 'different'}
                with self.assertRaisesRegex(RuntimeError, 'Different workloads'):
                    sweep(options)

    def test_cold_and_warm_must_match_before_reporting_speed(self):
        options = parse_args(self.files)
        row = dict(digest='same', seconds=3., games_per_second=1., learner_decisions_per_second=2.,
                   peak_allocated_MiB=8, peak_reserved_MiB=10, graphs={'net': {'fallback': 0}})
        for difference in [dict(digest='different'), dict(graphs={'net': {'fallback': 1}})]:
            with patch('rollout_bench.measure', side_effect=[row, row, {**row, **difference}]), \
                    redirect_stdout(StringIO()), self.assertRaisesRegex(RuntimeError, 'diverged'):
                graph_runs(options, {}, [], {})


if __name__ == '__main__':
    unittest.main()
