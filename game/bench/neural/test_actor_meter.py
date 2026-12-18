"""A disposable collection trial must leave recovery, PPO and replay evidence intact."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_bench
from actor_meter import TIMERS, Meter, measurements, compare


class ActorTest(unittest.TestCase):
    @staticmethod
    def report(mode):
        meter = Meter()
        stats = dict.fromkeys((*TIMERS, 'batches', 'neural_steps', 'readback_bytes', 'upload_bytes'), 0)
        for n, graph in ((384, 0), (384, 0), (64, 1), (64, 0), (63, 0), (8, 0), (1, 0)):
            for k in TIMERS:
                stats[k] += .25
            stats['batches'] += 1
            stats['neural_steps'] += n
            stats['readback_bytes'] += n*12
            stats['upload_bytes'] += n*64
            meter.observe((n, 96, 12), stats, stats['upload_bytes'], graph)
        stats['read_s'] += .01
        return [dict(arena=stats), dict(actor=meter.result(mode)), dict(arena={'games': 1}),
                dict(graphs=1, oom=0), dict(iteration=0)]

    def test_setup_capture_and_recovery_cannot_inflate_small_batches(self):
        data = measurements(self.report('stock'), 'stock', 1)
        other = measurements(self.report('actor'), 'actor', 1)
        compare(other, data)
        self.assertEqual(data['bands']['first_or_capture']['neural_steps'], 448)
        self.assertEqual(data['bands']['63']['neural_steps'], 63)
        self.assertEqual(data['bands']['128']['inference_s'], .25)
        self.assertEqual(data['bands']['1']['readback_bytes'], 12)
        for edit in ('dispatch', 'upload_bytes', 'captures'):
            invalid = deepcopy(data)
            if edit == 'dispatch':
                invalid['dispatch'][0] = 'f'*64
            else:
                invalid['bands']['63'][edit] += 1
            with self.assertRaises(ValueError):
                compare(other, invalid)

    def test_rejects_missing_frames_oom_and_misattributed_cost(self):
        for edit in ('total', 'width', 'oom', 'missing', 'extra'):
            rows = self.report('stock')
            if edit == 'total':
                rows[0]['arena']['inference_s'] += .001
            elif edit == 'width':
                groups = rows[1]['actor']['bands']
                groups['63'], groups['128'] = groups['128'], groups['63']
            elif edit == 'oom':
                rows[3]['oom'] = 1
            elif edit == 'missing':
                del rows[1]
            else:
                rows = rows[:2] + rows
            with self.assertRaises(ValueError):
                measurements(rows, 'stock', 1)

    def test_actor_failure_restores_memory_setting_and_policy_before_recovery(self):
        stock = actor_bench.arena._decide
        deterministic = torch.are_deterministic_algorithms_enabled()
        warn = torch.is_deterministic_algorithms_warn_only_enabled()
        settings = torch.utils.deterministic
        original = settings.fill_uninitialized_memory
        sim = SimpleNamespace(reference=False, shadow=True, defer_hashes=True)
        try:
            torch.use_deterministic_algorithms(True)
            settings.fill_uninitialized_memory = True

            def failed(**kwargs):
                self.assertFalse(settings.fill_uninitialized_memory)
                self.assertTrue(torch.are_deterministic_algorithms_enabled())
                self.assertIsNot(actor_bench.arena._decide, stock)
                raise RuntimeError('interrupted collection')

            with self.assertRaisesRegex(RuntimeError, 'interrupted collection'):
                actor_bench.measure(failed, 'actor', simulator=sim, packed_rollout=True)
            sim.reference = True
            recovered = actor_bench.measure(lambda **kw: settings.fill_uninitialized_memory, 'actor', simulator=sim)
            self.assertTrue(recovered)
            self.assertIs(actor_bench.arena._decide, stock)
        finally:
            settings.fill_uninitialized_memory = original
            torch.use_deterministic_algorithms(deterministic, warn_only=warn)
