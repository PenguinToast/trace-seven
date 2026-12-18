"""CPU-only coverage of PPO profiling, scheduling and exact replay checks."""
from contextlib import contextmanager, redirect_stderr
from copy import copy
from io import StringIO
from pathlib import Path
import random
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch
from torch.optim.optimizer import register_optimizer_step_pre_hook

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_bench
import pack_bench
from learning import batches
from resident import Resident
from test_belief_loss import learner, seat


class CatalogueSweepTest(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        self.addCleanup(torch.set_deterministic_debug_mode, torch.get_deterministic_debug_mode())
        torch.use_deterministic_algorithms(True)
        self.arms = ['padding', 'padding-live', 'padding-segment']
        self.opts = index_bench.arguments(['run', '--arms', *self.arms, '--repeat', '1'])
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=2, profile=True, bucket=True)
        self.data = (*learner(), [seat(0), seat(1)], args)

    def test_live_and_segmented_backward_coverage_across_copies(self):
        records = []
        net, opt, *_ = self.data
        original = Resident.readout_layout, Resident.__init__
        with patch.object(index_bench, 'capture', return_value=self.data), \
                patch.object(index_bench, 'emit', side_effect=lambda **row: records.append(row)):
            index_bench.benchmark(self.opts)
        self.assertTrue(self.opts.require_exact)
        self.assertEqual(self.opts.epochs, 2)
        self.assertEqual(original, (Resident.readout_layout, Resident.__init__))
        self.assertFalse(net.text._forward_hooks)
        self.assertFalse(opt.state)
        self.assertEqual(net._index_mode, 'dense')
        arms = ['dense', *self.arms]
        self.assertEqual([r['arm'] for r in records[:-1]], arms + arms[::-1])
        for r in records[:-1]:
            self.assertTrue(r['exact'])
            for key in ('parameter_sha256', 'optimizer_sha256', 'probe_sha256', 'metrics'):
                self.assertEqual(r[key], records[0][key])
            if r['arm'] in index_bench.CATALOGUE:
                for k, live, zero in (('board', 80, 30), ('actions', 44, 44)):
                    stats = r['catalogue_reads'][k]
                    self.assertEqual(stats['calls'], 6)
                    self.assertEqual(stats['reduced'], live)
                    self.assertEqual(stats['zero'], zero)
                    self.assertEqual(stats['segmented'], zero if r['arm'] == 'padding-segment' else 0)
        self.assertEqual(set(records[-1]['warm_updates_s']), set(arms))

    def test_bad_configuration_or_changed_probe_fails_closed(self):
        self.assertFalse(index_bench.CATALOGUE.keys() & set(index_bench.arguments(['run']).arms))
        for flags in (self.arms[1:], self.arms[:2], [*self.arms, '--epochs', '1']):
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                index_bench.arguments(['run', '--arms', *flags])
        def drift(*args, **kwargs):
            report, vectors = pack_bench.trial(*args, **kwargs)
            if args[0].text._forward_hooks:
                vectors[2].add_(.2)
            return report, vectors
        with patch.object(index_bench, 'capture', return_value=self.data), \
                patch.object(index_bench, 'trial', side_effect=drift), patch.object(index_bench, 'emit'), \
                self.assertRaisesRegex(RuntimeError, 'fixed probe'):
            index_bench.benchmark(self.opts)


class PrefillTest(unittest.TestCase):
    def setUp(self):
        torch.set_num_threads(1)
        self.addCleanup(torch.set_deterministic_debug_mode, torch.get_deterministic_debug_mode())
        self.settings = torch.utils.deterministic
        self.addCleanup(setattr, self.settings, 'fill_uninitialized_memory', self.settings.fill_uninitialized_memory)
        torch.use_deterministic_algorithms(True)
        self.settings.fill_uninitialized_memory = True
        self.opts = index_bench.arguments(['run', '--arms', 'padding', 'padding-no-prefill', '--repeat', '1'])
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=self.opts.epochs, profile=True, bucket=True)
        self.data = (*learner(), [seat(0), seat(1)], args)

    def test_only_timed_and_profiled_updates_drop_prefill_and_match_stock(self):
        self.opts.profile_batches = 1
        records, updates = [], []
        net, opt, *_ = self.data
        forward = type(net).forward

        def observe(model, *args, **kwargs):
            self.assertTrue(torch.are_deterministic_algorithms_enabled())
            if torch.is_grad_enabled():
                updates.append((model._index_mode, self.settings.fill_uninitialized_memory))
            else:
                self.assertTrue(self.settings.fill_uninitialized_memory)
            return forward(model, *args, **kwargs)

        @contextmanager
        def trace(*_):
            yield [dict(cpu={})]

        with patch.object(index_bench, 'capture', return_value=self.data), \
                patch.object(index_bench, 'emit', side_effect=lambda **r: records.append(r)), \
                patch.object(index_bench, 'profile_steps', trace), patch.object(type(net), 'forward', observe):
            index_bench.benchmark(self.opts)
        # Cold then reversed warm trials, followed by independent profiles.
        order = [('dense', True), ('padding', True), ('padding', False)]
        self.assertEqual(updates, [mode for mode in order + order[::-1] + order for _ in range(6)])
        trials = [r for r in records if 'cold' in r]
        self.assertEqual(len(trials), 6)
        self.assertTrue(self.settings.fill_uninitialized_memory)
        self.assertEqual(net._index_mode, 'dense')
        self.assertFalse(opt.state)
        for row in trials:
            self.assertEqual(row['ppo_prefill'], row['arm'] != 'padding-no-prefill')
            self.assertTrue(row['exact'])
            for k in ('state_sha256', 'probe_sha256', 'optimizer_sha256', 'parameter_sha256', 'metrics'):
                self.assertEqual(row[k], trials[0][k])
        summary, = [r for r in records if 'warm_seconds' in r]
        self.assertEqual(set(summary['warm_updates_s']), {'dense', *self.opts.arms})

    def test_reject_disabled_or_non_strict_baseline_and_restore_after_error(self):
        self.assertNotIn('padding-no-prefill', index_bench.arguments(['run']).arms)
        self.assertTrue(self.opts.require_exact)
        for flags in [['padding-no-prefill'], [*self.opts.arms, '--epochs', '1'], [*self.opts.arms, 'select']]:
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                index_bench.arguments(['run', '--arms', *flags])
        self.settings.fill_uninitialized_memory = False
        with patch.object(index_bench, 'capture') as capture, self.assertRaisesRegex(RuntimeError, 'prefill'):
            index_bench.benchmark(self.opts)
        capture.assert_not_called()
        self.assertFalse(self.settings.fill_uninitialized_memory)
        self.settings.fill_uninitialized_memory = True
        for mode in (0, 1):
            torch.set_deterministic_debug_mode(mode)
            with self.assertRaisesRegex(RuntimeError, 'strict deterministic'), pack_bench.ppo_prefill(False):
                self.fail('Accepted a non-strict algorithm setting')
        torch.use_deterministic_algorithms(True)
        with self.assertRaisesRegex(RuntimeError, 'interrupted'), pack_bench.ppo_prefill(False):
            self.assertFalse(self.settings.fill_uninitialized_memory)
            raise RuntimeError('interrupted')
        self.assertTrue(self.settings.fill_uninitialized_memory)

    def test_fail_immediately_on_probe_drift_even_when_state_and_metrics_match(self):
        def trial(*_, prefill, **kwargs):
            report = dict(state_sha256='same', metrics=[{}, {}], ppo_prefill=prefill)
            return report, (torch.ones(1), torch.ones(1), torch.tensor([float(prefill)]))

        with patch.object(index_bench, 'capture', return_value=self.data), patch.object(index_bench, 'emit'), \
                patch.object(index_bench, 'trial', trial), self.assertRaisesRegex(RuntimeError, 'drift from stock'):
            index_bench.benchmark(self.opts)


@contextmanager
def markers(events):
    with patch.object(torch.cuda, 'synchronize', lambda device: events.append('sync')), \
         patch.object(torch.cuda.nvtx, 'range_push', events.append), \
         patch.object(torch.cuda.nvtx, 'range_pop', lambda: events.append('pop')), \
         patch.object(index_bench, 'profile_steps', side_effect=AssertionError('torch.profiler')):
        yield


class PooledSweepTest(unittest.TestCase):
    def test_pooled_reads_cover_two_passes_and_leave_capture_untouched(self):
        from model import Policy
        from test_belief_loss import SPEC
        torch.set_num_threads(1)
        opts = index_bench.arguments(['run', '--arms', 'padding', 'pooled-padding', '--repeat', '1'])
        torch.manual_seed(853)
        net = Policy(SPEC, width=16, depth=3, mechanics=True)
        opt = torch.optim.AdamW(net.parameters(), lr=3e-6)
        seqs = [seat(0), seat(1)]
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=opts.epochs, profile=True)
        records = []
        with (patch.object(index_bench, 'capture', return_value=(net, opt, seqs, args)),
              patch.object(index_bench, 'emit', side_effect=lambda **kw: records.append(kw))):
            index_bench.benchmark(opts)
        self.assertEqual(opts.epochs, 2)
        self.assertFalse(opt.state)
        self.assertEqual(net._index_mode, 'dense')
        self.assertTrue(all('forward' not in vars(b) for b in net.blocks))
        pooled = [r for r in records[:-1] if 'cross_reads' in r]
        self.assertEqual(len(pooled), 2)
        self.assertEqual(pooled[0]['cross_reads'], pooled[1]['cross_reads'])
        self.assertEqual(pooled[0]['probe_sha256'], pooled[1]['probe_sha256'])
        self.assertGreater(pooled[0]['cross_reads']['calls'], 0)
        self.assertTrue(records[-1]['exact']['padding'])


class PointerSweepTest(unittest.TestCase):
    def test_explicit_two_pass_sweep_checks_all_reads_and_restores_dense_probe(self):
        torch.set_num_threads(1)
        self.assertFalse(index_bench.POINTERS.keys() & set(index_bench.arguments(['run']).arms))
        for flags in [['padding-both'], ['padding', 'padding-both', 'links'],
                      ['padding', 'padding-prior', '--epochs', '1']]:
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                index_bench.arguments(['run', '--arms', *flags])
        opts = index_bench.arguments(['run', '--arms', 'padding', *index_bench.POINTERS,
                                      '--repeat', '1', '--require-exact'])
        net, opt = learner()
        seqs = [seat(0), seat(1)]
        for s in seqs:
            for row in s.rows[1:]:
                row[52:56] = [1, 22, 0, 1]
                row[182:184] = [4, 3]
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=opts.epochs, profile=True)
        records = []
        with patch.object(index_bench, 'capture', return_value=(net, opt, seqs, args)), \
                patch.object(index_bench, 'emit', side_effect=lambda **kw: records.append(kw)):
            index_bench.benchmark(opts)
        self.assertNotIn('_pointer_read', vars(net))
        self.assertEqual(net._index_mode, 'dense')
        arms = ['dense', *opts.arms]
        self.assertEqual([r['arm'] for r in records[:-1]], arms + arms[::-1])
        self.assertEqual(set(records[-1]['warm_updates_s']), set(arms))
        for r in records[:-1]:
            self.assertTrue(r['exact'])
            for k in ('parameter', 'optimizer', 'probe'):
                self.assertEqual(records[0][k + '_sha256'], r[k + '_sha256'])
            if r['arm'] in index_bench.POINTERS:
                reads = r['pointer_reads']
                actions = sum(m['padding']['actions']['allocated'] for m in r['metrics'])
                self.assertEqual(reads['pointers'], 0 if r['arm'] == 'padding-prior' else 2 * actions)
                self.assertEqual(reads['prior'], 0 if r['arm'] == 'padding-pointers' else 96)
            else:
                self.assertNotIn('pointer_reads', r)

    def test_disconnected_optimization_cannot_pass_as_an_exact_speedup(self):
        net, opt = learner()
        opts = index_bench.arguments(['run', '--arms', 'padding', 'padding-both', '--repeat', '0'])
        record = dict(state_sha256='same', metrics=[dict(padding={'actions': dict(allocated=4),
                                                                 'board': dict(allocated=8)})] * 2)
        with patch.object(index_bench, 'capture', return_value=(net, opt, [], None)), \
                patch.object(index_bench, 'trial', return_value=(record, (torch.zeros(1),) * 3)), \
                patch.object(index_bench, 'emit'), self.assertRaisesRegex(RuntimeError, 'coverage'):
            index_bench.benchmark(opts)
        self.assertNotIn('_pointer_read', vars(net))


class PassSixTest(unittest.TestCase):
    def test_full_pass_bands_preserve_every_block_tail_and_future_draws(self):
        # 85 blocks cross two 16-group windows and leave one partial batch.
        # Exercise both maxima away from the first step and both 6/7 and 12/13.
        seqs = [SimpleNamespace(rows=[(20 + (s*13 + j*7) % 31, (1, 6, 7, 12, 13)[(s+j) % 5])
                                      for j in range(9)]) for s in range(17)]
        blocks = [(s, j) for s in range(len(seqs)) for j in range(0, 9, 2)]
        ids = {id(seq): i for i, seq in enumerate(seqs)}

        def key(block, width):
            s, j = block
            b, a = zip(*seqs[s].rows[j:j+2])
            return (max(a) + width - 1) // width, max(b)

        def schedule(rng, bucket):
            return [[(ids[id(seq)], j) for seq, j in group]
                    for group in batches(seqs, 2, 4, rng, bucket)]

        for factory in (np.random.default_rng, random.Random):
            ref, dense, alternative = (factory(17) for _ in range(3))
            for epoch in range(3):
                with self.subTest(rng=factory, epoch=epoch):
                    shuffled = list(blocks)
                    ref.shuffle(shuffled)
                    full, tail = shuffled[:-1], shuffled[-1:]
                    # Recreate the incumbent independently, including the old shallow copy.
                    order, expected = copy(ref), []
                    for i in range(0, len(full), 32):
                        part = sorted(full[i:i+32], key=lambda x: key(x, 8))
                        groups = [part[j:j+2] for j in range(0, len(part), 2)]
                        order.shuffle(groups)
                        expected.extend(groups)
                    self.assertEqual(schedule(dense, True), expected + [tail])
                    actual = schedule(alternative, 'pass-six')
                    self.assertEqual(actual[-1], tail)
                    self.assertCountEqual(sum(actual, []), blocks)
                    ranked = sorted(full, key=lambda x: key(x, 6))
                    by_band = [ranked[j:j+2] for j in range(0, len(full), 2)]
                    self.assertCountEqual(actual[:-1], by_band)
                    self.assertNotEqual(actual[:-1], by_band)
                    if factory is random.Random:
                        self.assertEqual(alternative.getstate(), ref.getstate())
                    else:
                        self.assertEqual(alternative.bit_generator.state, ref.bit_generator.state)

    def test_timed_and_profiled_trials_train_both_passes_without_mutating_capture(self):
        torch.set_num_threads(1)
        self.assertNotIn('pass-six', index_bench.arguments(['run']).arms)
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            index_bench.arguments(['run', '--arms', 'pass-six', '--require-exact'])
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            index_bench.arguments(['run', '--arms', 'pass-six', 'pass-six-padding'])
        opts = index_bench.arguments(['run', '--arms', 'pass-six-padding', 'padding', 'pass-six',
                                      '--repeat', '1', '--profile-batches', '1'])
        net, opt = learner()
        initial = index_bench.state_digest(net, opt)
        seqs = [seat(i % 2) for i in range(3)]
        # Only one full group needs both of these wide menus once regrouped.
        for seq in seqs[:2]:
            row = seq.rows[0]
            seq.rows[0] = np.concatenate((row[:-4], np.tile(row[180:216], 5), row[-4:]))
            seq.rows[0][1] = 7
            seq.behavior[0] = (-np.log(7), *seq.behavior[0][1:])
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=2, profile=True, bucket=True)
        records, steps = [], []

        @contextmanager
        def profile(*_):
            yield [dict(cpu={})]

        def gradient(optimizer, *_):
            steps.append(any(p.grad is not None and torch.count_nonzero(p.grad)
                             for group in optimizer.param_groups for p in group['params']))

        with patch.object(index_bench, 'capture', return_value=(net, opt, seqs, args)), \
                patch.object(index_bench, 'emit', side_effect=lambda **kw: records.append(kw)), \
                patch.object(index_bench, 'profile_steps', profile), register_optimizer_step_pre_hook(gradient):
            index_bench.benchmark(opts)
        self.assertIs(args.bucket, True)
        self.assertEqual(index_bench.state_digest(net, opt), initial)
        # Cold, reversed warm and profiling, four arms, two epochs, five updates.
        self.assertEqual(steps, [True] * (3 * 4 * 2 * 5))
        warm = {r['arm']: r for r in records if r.get('cold') is False}
        self.assertNotEqual(warm['dense']['state_sha256'], warm['pass-six']['state_sha256'])
        summary, = [r for r in records if 'padding_speedup' in r]
        for original, padded in [('dense', 'padding'), ('pass-six', 'pass-six-padding')]:
            for field in ('verified_order', 'state_sha256', 'metrics', 'max_abs_delta'):
                self.assertEqual(warm[original][field], warm[padded][field])
            self.assertEqual(warm[padded]['verified_order'], original)
            self.assertEqual(summary['padding_speedup'][original], warm[original]['seconds'] / warm[padded]['seconds'])
        for arm in ('dense', 'pass-six'):
            self.assertEqual([(m['steps'], m['choices']) for m in warm[arm]['metrics']], [(15, 12)] * 2)
            self.assertNotEqual(warm[arm]['state_sha256'], initial)
        self.assertLess(sum(m['padding']['actions']['allocated'] for m in warm['pass-six']['metrics']),
                        sum(m['padding']['actions']['allocated'] for m in warm['dense']['metrics']))

    def test_padding_rejects_probe_drift_even_with_matching_state_and_metrics(self):
        opts = index_bench.arguments(['run', '--arms', 'padding', 'pass-six', 'pass-six-padding', '--repeat', '0'])
        net, opt = learner()
        args = SimpleNamespace(length=2, batch=4, bucket=True)
        original = torch.zeros(1)

        def trial(net, opt, sequences, config, *args, **kwargs):
            drift = config.bucket == 'pass-six' and net._index_mode == 'padding'
            return dict(state_sha256='constant', metrics=[]), (original, original, original + int(drift))

        with patch.object(index_bench, 'capture', return_value=(net, opt, [], args)), \
                patch.object(index_bench, 'emit'), patch.object(index_bench, 'trial', trial), \
                self.assertRaisesRegex(RuntimeError, 'probe within pass-six'):
            index_bench.benchmark(opts)


class IncidenceTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_both_channels_collisions_missing_links_and_gradients(self):
        net, _ = learner()
        board = torch.zeros((2, 6, 32), dtype=torch.int32)
        board[0, 1:4, 20] = torch.tensor([6, 6, 1])
        board[0, 2:5, 21] = torch.tensor([6, 2, 1])
        pieces = torch.randn(2, 6, 16, requires_grad=True)
        upstream = torch.randn_like(pieces)
        inputs = [pieces, *net.send.parameters(), *net.receive.parameters(), *net.local_norm.parameters()]
        for bounds in [((1, 4), (2, 5)), ((0, 1), (0, 1))]:
            dense = net._members(pieces, board)
            actual = index_bench.incidence_members(net, pieces, board, link_bounds=bounds)
            torch.testing.assert_close(actual, dense)
            torch.testing.assert_close(torch.autograd.grad(actual, inputs, upstream),
                                       torch.autograd.grad(dense, inputs, upstream))
            board.zero_()
        for kwargs in [dict(offsets=torch.tensor([0, 6])), dict(prefix=1), dict(link_bounds=None),
                       dict(link_bounds=((0, 7), (0, 1)))]:
            with self.assertRaisesRegex(ValueError, 'bounded dense'):
                index_bench.incidence_members(net, pieces, board, **({'link_bounds': bounds} | kwargs))

    def test_timed_and_profiled_replays_leave_original_dense_probe_and_schedule(self):
        self.assertNotIn(index_bench.INCIDENCE, index_bench.arguments(['run']).arms)
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            index_bench.arguments(['run', '--arms', 'incidence-padding', 'pass-six'])
        opts = index_bench.arguments(['run', '--arms', 'links-padding', 'incidence-padding',
                                      '--repeat', '1', '--profile-batches', '1', '--require-exact'])
        net, opt = learner()
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=2, profile=True)
        data = (net, opt, [seat(0), seat(1)], args)
        records, calls = [], []
        original = index_bench.incidence_members

        def observe(model, *a, **kw):
            self.assertIsNot(model, net)
            calls.append((model._index_mode, torch.is_grad_enabled()))
            return original(model, *a, **kw)

        @contextmanager
        def trace(*_):
            yield [dict(cpu={})]

        with patch.object(index_bench, 'capture', return_value=data), patch.object(index_bench, 'profile_steps', trace), \
                patch.object(index_bench, 'emit', side_effect=lambda **kw: records.append(kw)), \
                patch.object(index_bench, 'incidence_members', observe):
            index_bench.benchmark(opts)
            self.assertEqual(calls, ([('padding', True)] * 6 + [('padding', False)]) * 2 + [('padding', True)] * 6)
            self.assertNotIn('_members', vars(net))
            warm = [r for r in records if r.get('cold') is False]
            self.assertEqual(len(warm), 3)
            for field in ('state_sha256', 'parameter_sha256', 'optimizer_sha256', 'probe_sha256'):
                self.assertEqual(len({r[field] for r in warm}), 1)
            # Target 5 exceeds the four pieces in the repeated tail row.
            data[2][0].rows[-1][52 + 20] = 5
            layout = index_bench.configure_arm(net, 'incidence-padding')
            with self.assertRaisesRegex(ValueError, 'outside its observation'), \
                    index_bench.routing(net, 'incidence-padding'):
                index_bench.trial(*data, 'skip', **layout)
            self.assertNotIn('_members', vars(net))

    def test_probe_or_optimizer_drift_cannot_pass_exact_gate(self):
        opts = index_bench.arguments(['run', '--arms', 'links-padding', 'incidence-padding',
                                      '--repeat', '0', '--require-exact'])
        net, opt = learner()
        for field in range(3):
            def trial(*args, **kwargs):
                vectors = [torch.zeros(1) for _ in range(3)]
                if '_members' in vars(net):
                    vectors[field][0] = 1
                return dict(state_sha256='same', metrics=[]), vectors

            with patch.object(index_bench, 'capture', return_value=(net, opt, [], None)), \
                    patch.object(index_bench, 'emit') as emit, patch.object(index_bench, 'trial', trial), \
                    self.assertRaisesRegex(RuntimeError, 'fixed probe'):
                index_bench.benchmark(opts)
            self.assertFalse(emit.call_args.kwargs['exact']['incidence-padding'])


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

    def test_move_packing_applies_to_both_passes_and_keeps_dense_validation(self):
        net, opt = learner()
        initial = index_bench.state_digest(net, opt)
        args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2, belief_mode='none',
                               device='cpu', seed=17, epochs=2, profile=True)
        data = (net, opt, [seat(0), seat(1)], args)
        arms = ['padding', 'readout-padding', 'moves-padding']
        opts = index_bench.arguments(['run', '--arms', *arms, '--repeat', '1', '--profile-batches', '1'])
        records, calls = [], []
        forward = type(net)._packed_moves

        def observe(model, *a, **kw):
            self.assertTrue(torch.is_grad_enabled())
            self.assertEqual(model._index_mode, 'padding')
            calls.append(True)
            return forward(model, *a, **kw)

        @contextmanager
        def trace(*_):
            yield [dict(cpu={})]

        with patch.object(index_bench, 'capture', return_value=data), \
                patch.object(index_bench, 'emit', side_effect=lambda **kw: records.append(kw)), \
                patch.object(index_bench, 'profile_steps', trace), patch.object(type(net), '_packed_moves', observe):
            index_bench.benchmark(opts)
        self.assertEqual(initial, index_bench.state_digest(net, opt))
        self.assertFalse(net._pack_moves)
        self.assertEqual(net._index_mode, 'dense')
        self.assertEqual(len(calls), 3 * 2 * 3)  # cold, warm, profile × two epochs × three minibatches
        warm = {r['arm']: r for r in records if r.get('cold') is False}
        self.assertNotIn('readout_rows', warm['padding'])
        for arm in ('readout-padding', 'moves-padding'):
            row = warm[arm]
            # Menus of size 2, 3, 2, 1, 3 plus the repeated final step per seat.
            self.assertEqual(row['readout_rows'], 2 * 2 * (2 + 3 + 2 + 1 + 3 + 3))
            self.assertEqual(row['dense_action_slots'], sum(
                m['padding']['actions']['allocated'] for m in row['metrics']))
            self.assertGreater(row['omitted_readout_rows'], 0)
            self.assertEqual([(m['steps'], m['choices']) for m in row['metrics']], [(10, 8)] * 2)
            self.assertLess(row['max_abs_delta']['probe'], 1e-4)


if __name__ == '__main__':
    unittest.main()
