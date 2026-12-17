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
from inference import bucket, buffers, estimate_shapes, populate, RolloutGraphs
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
    def _lean_cpu(self, bf16=False):
        spec = dict(version=2, dimensions=dict(board=32, actions=36),
                    cardIds=['sure_gamble', 'palisade'])
        net = Policy(spec, width=32, depth=2).eval()
        # Exercise the real cache and forward code on CPU, bypassing only
        # the constructor's CUDA check. Never capture or replay a CUDA graph.
        with patch.object(Policy, 'device', torch.device('cuda')):
            graph = RolloutGraphs(net, bf16, compact=True, lean=True)
        return net, graph

    def test_lean_catalog_reuses_storage_across_weight_updates_and_invalidations(self):
        net, graph = self._lean_cpu()
        data = inputs('cpu', 3, 9, 2)
        with torch.inference_mode():
            graph._refresh_catalog()
            table = graph._cards
            with patch.object(net.text, 'forward', wraps=net.text.forward) as project:
                graph._refresh_catalog()
                project.assert_not_called()
                for tensor in (net.design.weight, net.text.weight, net.prints):
                    before = table.clone()
                    tensor.mul_(.5)
                    graph._refresh_catalog()
                    self.assertIs(table, graph._cards)
                    self.assertFalse(torch.equal(before, table))
                self.assertEqual(project.call_count, 3)
                net.train()
                graph._refresh_catalog()
                net.eval()
                graph._refresh_catalog()
                self.assertEqual(project.call_count, 5)
                before = table.clone()
                net.text.weight.data.zero_()  # simulate an unversioned copy at a lease boundary
                graph.invalidate_catalog()
                graph._refresh_catalog()
                self.assertFalse(torch.equal(before, table))
                self.assertEqual(project.call_count, 6)
                with patch.object(net.belief, 'forward', side_effect=AssertionError):
                    lean = graph._forward(data, capture=True)
                self.assertEqual(project.call_count, 6)
                self.assertIsNone(net._catalog)
                self.assertIsNone(lean[2])
            expected = net(*data)
            self.assertIsNotNone(expected[2])
            for i in (0, 1, 3):
                torch.testing.assert_close(lean[i], expected[i], atol=0, rtol=0)

            # A failed refresh cannot silently reuse an existing capture.
            replay = Mock()
            graph.entries[(4, 160, 32)] = (None, replay, None)
            net.design.weight.mul_(.5)
            with patch.object(graph, '_refresh_catalog', side_effect=torch.cuda.OutOfMemoryError()):
                fallback = graph(*data)
            replay.replay.assert_not_called()
            self.assertEqual(graph.fallback, 1)
            expected = net(*data)
            for i in (0, 1, 3):
                torch.testing.assert_close(fallback[i], expected[i], atol=0, rtol=0)

    @torch.inference_mode()
    def test_lean_unversioned_catalog_and_dynamic_fallback_keep_their_own_precision(self):
        net, graph = self._lean_cpu(bf16=True)
        data = inputs('cpu', 1, 3, 2)
        graph._refresh_catalog()
        self.assertTrue(net.text.weight.is_inference())
        address = graph._cards.data_ptr()
        net.text.weight.mul_(.25)
        graph._refresh_catalog()
        self.assertEqual(address, graph._cards.data_ptr())
        with torch.autocast('cpu', dtype=torch.bfloat16):
            net(*data)
            torch.testing.assert_close(graph._cards, net._catalog, atol=0, rtol=0)
        # Stale BF16 eval cache must not affect FP32 fallback after OOM.
        with patch.object(graph, '_capture', side_effect=torch.cuda.OutOfMemoryError()):
            with patch.object(net.belief, 'forward', side_effect=AssertionError):
                result = graph(*data)
                self.assertIsNone(result[2])
            self.assertIsNone(net._catalog)
            expected = net(*data)
            for i in (0, 1, 3):
                torch.testing.assert_close(result[i], expected[i], atol=0, rtol=0)
        # The dynamic overflow path also honors ambient autocast, even when
        # the prior call left an FP32 card table on the model.
        extra = inputs('cpu', 1, 193, 2)
        with torch.autocast('cpu', dtype=torch.bfloat16):
            result = graph(*extra)
            self.assertIsNone(result[2])
            self.assertIsNone(net._catalog)
            expected = net(*extra)
            for i in (0, 1, 3):
                torch.testing.assert_close(result[i], expected[i], atol=0, rtol=0)
        self.assertEqual(graph.fallback, 2)

    def test_lean_cuda_replays_refresh_all_shapes_after_updates(self):
        if not torch.cuda.is_available() or not torch.cuda.device_count():
            self.skipTest('CUDA hardware required')
        for bf16 in (False, True):
            if bf16 and not torch.cuda.is_bf16_supported():
                continue
            spec = dict(version=2, dimensions=dict(board=32, actions=36),
                        cardIds=['sure_gamble', 'palisade'])
            net = Policy(spec, width=32, depth=2).cuda().eval()
            lean = RolloutGraphs(net, bf16, compact=True, lean=True)
            ordinary = RolloutGraphs(net, bf16, compact=True)
            with torch.inference_mode(), torch.autocast('cuda', dtype=torch.bfloat16, enabled=bf16):
                for n in (3, 1, 3, 1):
                    batch = inputs('cuda', n, 5, 2)
                    net.design.weight.add_(.5)
                    net.text.weight.mul_(.5)
                    net.eval()
                    got = lean(*batch)
                    expected = ordinary(*batch)
                    for i in (0, 1, 3):
                        torch.testing.assert_close(got[i], expected[i], atol=0, rtol=0)
            self.assertEqual((lean.replays, lean.fallback, len(lean.entries)), (4, 0, 2))

    def test_compact_tail_caps_and_exact_overflow_cost(self):
        for n, expected in [(1, 1), (2, 4), (5, 8), (9, 16), (17, 32), (33, 64),
                            (65, 96), (96, 96), (97, 128), (1024, 1024)]:
            self.assertEqual(bucket(n, 160, 32, compact=True), (expected, 160, 32))
        for b, a in [(161, 1), (1, 33), (192, 64)]:
            self.assertEqual(bucket(5, b, a, compact=True), (16, 192, 64))
        for shape in [(1, 50, 65), (1, 193, 2), (1025, 10, 1)]:
            self.assertIsNone(bucket(*shape, compact=True))
        trace = [(3, 80, 5), (4, 160, 32), (1, 161, 3), (2, 150, 71)]
        self.assertEqual(estimate_shapes(trace, compact=True), dict(
            graphs=2, fallback=1, lanes=26,
            board_rows=8*160 + 16*192 + 2*150, action_rows=8*32 + 16*64 + 2*71))
        self.assertEqual(estimate_shapes(trace), dict(
            graphs=1, fallback=1, lanes=50,
            board_rows=48*192 + 2*150, action_rows=48*64 + 2*71))

    @torch.inference_mode()
    def test_compact_padding_preserves_real_policy_targets_and_memory(self):
        spec = dict(version=2, dimensions=dict(board=32, actions=36),
                    cardIds=['sure_gamble', 'palisade'])
        net = Policy(spec, width=32, depth=2).eval()
        for n, b, m in [(3, 159, 32), (1, 161, 33)]:
            data = inputs('cpu', n, b, m)
            data[1][:, -1, 0] = 2
            data[2][:, :, 0] = 1
            data[2][:, -1, 3] = b  # final legal move targets the last board row
            expected = net(*data)
            padded = buffers(data, bucket(n, b, m, compact=True))
            populate(padded, data)
            got = net(*padded)
            self.assertTrue(got[0][:n, m:].isneginf().all())
            torch.testing.assert_close(got[0][:n, :m], expected[0])
            torch.testing.assert_close(got[1][:n], expected[1])
            torch.testing.assert_close(got[-1][:n], expected[-1])

    def test_compact_oom_is_scoped_to_one_shape_and_fallback_keeps_every_action(self):
        net = Mock()
        net.device.type = 'cuda'
        graph = RolloutGraphs(net, bf16=True, compact=True)
        with patch.object(graph, '_capture', side_effect=torch.cuda.OutOfMemoryError()) as capture:
            for b, m in [(160, 32), (159, 31), (161, 32), (192, 65)]:
                data = inputs('cpu', 16, b, m)
                self.assertIs(graph(*data), net.return_value)
                self.assertIs(net.call_args.args[1], data[1])
                self.assertIs(net.call_args.args[2], data[2])
            self.assertEqual(capture.call_count, 2)
            self.assertEqual(graph.oom, {(16, 160, 32), (16, 192, 64)})
            self.assertEqual(graph.fallback, 4)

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
        if not torch.cuda.is_available() or not torch.cuda.device_count():
            self.skipTest('CUDA hardware required')
        for compact in (False, True):
            with self.subTest(compact=compact):
                self._check_replay(compact)

    def _check_replay(self, compact):
        net = Policy(schema(2), width=32, depth=2).cuda().eval()
        graph = RolloutGraphs(net, bf16=False, compact=compact)
        previous = None
        for n, b, m in [(8, 24, 6), (3, 13, 4), (6, 10, 3), (1, 161, 33), (1, 1, 65)]:
            data = inputs('cuda', n, b, m)
            net.text.weight.mul_(.25)
            net.eval()  # clear the static card table as at a rollout boundary
            got = graph(*data)
            if previous is not None:
                torch.testing.assert_close(previous, saved, atol=0, rtol=0)
            previous = got[-1]
            saved = previous.clone()
            padded = data
            size = bucket(n, b, m, compact=compact)
            if size is not None:
                padded = buffers(data, size)
                populate(padded, data)
            expected = net(*padded)
            torch.testing.assert_close(got[0], expected[0][:n, :m])
            torch.testing.assert_close(got[1], expected[1][:n])
            torch.testing.assert_close(got[-1], expected[-1][:n])
        self.assertEqual((graph.replays, graph.fallback), (4, 1))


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
