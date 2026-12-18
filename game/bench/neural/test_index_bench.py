"""CPU-only coverage of external PPO profiling and its exact replay check."""
from contextlib import contextmanager, redirect_stderr
from io import StringIO
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch
from torch.optim.optimizer import register_optimizer_step_pre_hook

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_bench
from resident import Resident
from test_belief_loss import learner, seat


@contextmanager
def markers(events):
    with patch.object(torch.cuda, 'synchronize', lambda device: events.append('sync')), \
         patch.object(torch.cuda.nvtx, 'range_push', events.append), \
         patch.object(torch.cuda.nvtx, 'range_pop', lambda: events.append('pop')), \
         patch.object(index_bench, 'profile_steps', side_effect=AssertionError('torch.profiler')):
        yield


class UpdateRangeTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_only_fourth_gather_through_step_after_epoch_boundary_and_identical_outcome(self):
        net, opt = learner()
        initial = index_bench.state_digest(net, opt)
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               seed=17, epochs=2)
        data = (net, opt, [seat(0), seat(1)], args)
        events = []

        def spy(owner, method):
            original = getattr(owner, method)

            def observed(*a, **kw):
                events.append(method)
                return original(*a, **kw)
            return patch.object(owner, method, observed)

        with markers(events), spy(Resident, 'gather'), spy(type(net), 'forward'), \
                spy(torch.Tensor, 'backward'), spy(torch.nn.utils, 'clip_grad_norm_'), \
                register_optimizer_step_pre_hook(lambda *_: events.append('step')), \
                spy(index_bench, 'state_digest'):
            report = index_bench.profile_update(data)
        step = ['gather', 'forward', 'backward', 'clip_grad_norm_', 'step']
        self.assertEqual(events, step * 6 + ['state_digest'] + step * 3
                         + ['sync', 'trace7-update'] + step + ['sync', 'pop']
                         + step * 2 + ['state_digest'])
        self.assertEqual(report['total_updates'], 6)
        self.assertEqual(report['rows'], 4)
        self.assertEqual(len(report['metrics']), 2)
        self.assertNotEqual(initial, report['state_sha256'])
        self.assertEqual(initial, index_bench.state_digest(net, opt))

    def test_failed_update_closes_range_and_restores_both_hooks(self):
        _, opt = learner()
        events = []
        cache = SimpleNamespace(gather=lambda *_: ((torch.zeros(1, 1),) * 3,))
        original = cache.gather
        with markers(events), self.assertRaisesRegex(RuntimeError, 'interrupted'):
            with index_bench.update_range(cache, opt, 'cpu'):
                for _ in range(3):
                    cache.gather([], 1, False)
                    opt.step()
                cache.gather([], 1, False)
                raise RuntimeError('interrupted')
        self.assertEqual(events, ['sync', 'trace7-update', 'sync', 'pop'])
        self.assertIs(cache.gather, original)
        opt.step()
        opt.step()  # A leaked post-hook would reject this as an extra update.
        with markers(events), self.assertRaisesRegex(RuntimeError, 'four complete'):
            with index_bench.update_range(cache, opt, 'cpu'):
                pass

    def test_rejects_changed_state_or_metrics(self):
        expected = ('sha', [{'choices': 1}])
        for changed in [('other', expected[1]), ('sha', [{'choices': 2}])]:
            with patch.object(index_bench, 'replay', side_effect=[(expected, None), (changed, {})]):
                with self.assertRaisesRegex(RuntimeError, 'NVTX replay changed'):
                    index_bench.profile_update(None)

    def test_final_synchronization_error_still_pops_exactly_once(self):
        _, opt = learner()
        events = []
        cache = SimpleNamespace(gather=lambda *_: ((torch.zeros(1, 1),) * 3,))
        with markers(events), patch.object(torch.cuda, 'synchronize',
                                           side_effect=[None, RuntimeError('async failure')]):
            with self.assertRaisesRegex(RuntimeError, 'async failure'):
                with index_bench.update_range(cache, opt, 'cpu'):
                    for _ in range(4):
                        cache.gather([], 1, False)
                        opt.step()
        self.assertEqual(events, ['trace7-update', 'pop'])

    def test_isolated_cuda_arm_only(self):
        default = index_bench.arguments(['run'])
        self.assertEqual(default.repeat, 2)
        self.assertFalse(set(default.arms) & index_bench.BOARD.keys())
        argv = ['run', '--device', 'cuda', '--nvtx-update']
        self.assertEqual(index_bench.arguments(argv).nvtx_update, 'dense')
        self.assertEqual(index_bench.arguments(argv + ['select']).nvtx_update, 'select')
        self.assertEqual(index_bench.arguments(argv + ['board-padding']).nvtx_update, 'board-padding')
        for flags in [['--device', 'cpu'], ['--profile-batches', '2'], ['--repeat', '0'],
                      ['--arms', 'select'], ['--require-exact']]:
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                index_bench.arguments(argv + flags)

    def test_board_arms_time_staging_once_and_profile_the_same_updates(self):
        net, opt = learner()
        initial = index_bench.state_digest(net, opt)
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=2, profile=True)
        data = (net, opt, [seat(0), seat(1)], args)
        opts = index_bench.arguments(['run', '--arms', 'board', 'board-padding',
                                      '--repeat', '1', '--profile-batches', '1'])
        records, reads = [], []
        forward = type(net).forward

        def observe(model, *a, **kw):
            if kw.get('board_layout') is not None:
                reads.append(model._index_mode)
            return forward(model, *a, **kw)

        @contextmanager
        def trace(*_):
            yield [dict(cpu={})]

        with patch.object(index_bench, 'capture', return_value=data), \
                patch.object(index_bench, 'emit', side_effect=lambda **kw: records.append(kw)), \
                patch.object(index_bench, 'profile_steps', trace), patch.object(type(net), 'forward', observe):
            index_bench.benchmark(opts)
        self.assertEqual(initial, index_bench.state_digest(net, opt))
        self.assertEqual(net._index_mode, 'dense')
        # Six updates per trial. Cold, reversed warm, then the profiled pass.
        order = ['dense'] * 6 + ['padding'] * 6
        self.assertEqual(reads, order + order[::-1] + order)
        warm = {r['arm']: r for r in records if r.get('cold') is False}
        summary, = [r for r in records if 'warm_seconds' in r]
        for arm in ('dense', 'board', 'board-padding'):
            row = warm[arm]
            self.assertEqual(summary['warm_seconds'][arm], row['seconds'])
            self.assertEqual(summary['warm_prep_s'][arm], row['prep_s'])
            self.assertEqual(summary['warm_updates_s'][arm], sum(row['epochs_s']))
            self.assertGreaterEqual(row['seconds'], row['prep_s'] + sum(row['epochs_s']))
            if arm != 'dense':
                # Two linked rows stay per-step, both registrations collapse per block.
                self.assertEqual((row['board_rows_live'], row['board_rows_unique']), (80, 64))
                self.assertEqual(row['board_rows_projected'], 64 + 6)
                self.assertEqual(row['board_rows_saved'], 96 - 70)


if __name__ == '__main__':
    unittest.main()
