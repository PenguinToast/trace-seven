"""The E248 comparison keeps the stock actor and changes allocation fill only in PPO."""
from contextlib import redirect_stdout
from copy import deepcopy
import io
import json
from pathlib import Path
import sys
from types import ModuleType
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import prefill_bench as worker
import prefill_plan as plan
import test_native_resume as fixture
from test_segment_bench import simulator


class PrefillTest(unittest.TestCase):
    def setUp(self):
        fixture.NativeResumeTest.setUp(self)
        settings = torch.utils.deterministic
        self.addCleanup(setattr, settings, 'fill_uninitialized_memory', settings.fill_uninitialized_memory)
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        settings.fill_uninitialized_memory = True
        # Exercise the exact generated harness, including its comparison and CLI.
        harness = plan.scripts()[plan.PREFIX + 'submission_bench.py']
        self.bench = ModuleType('paired_prefill')
        self.bench.__file__ = str(Path(__file__).with_name('submission_bench.py'))
        exec(compile(harness, self.bench.__file__, 'exec'), vars(self.bench))

    def pair(self, order, *, interrupt=False):
        net = native.Policy(fixture.SPEC, width=16, depth=2, mechanics=True)
        parent = self.folder / 'parent.pt'
        native.save(parent, net, native.native_optimizer(net, .001), 1, teacher_free=True)
        root = self.folder / order
        args = self.bench.arguments([str(self.workload), str(root), '--lane', 'scratch',
                                     '--checkpoint', str(parent), '--transfer', '--exe', __file__,
                                     '--parallel', '2', '--catalogue-padding', '--prefill-order', order])
        spec = dict(fixture.SPEC, profile=native.history_profile(False, False, False) + '-pass')
        play, epoch = native.play, native.epoch
        settings = torch.utils.deterministic

        def launch(cmd, *, stdout, **kwargs):
            self.assertEqual(Path(cmd[3]).name, 'prefill_bench.py')
            fills = []

            def checked_play(*a, **kw):
                self.assertTrue(settings.fill_uninitialized_memory)
                return play(*a, **kw)

            def checked_epoch(*a, **kw):
                self.assertTrue(torch.are_deterministic_algorithms_enabled())
                self.assertFalse(torch.is_deterministic_algorithms_warn_only_enabled())
                fills.append(settings.fill_uninitialized_memory)
                if interrupt:
                    self.assertFalse(fills[-1])
                    raise RuntimeError('interrupted update')
                return epoch(*a, **kw)

            log = io.StringIO()
            with (patch.object(native, 'play', checked_play), patch.object(native, 'epoch', checked_epoch),
                  redirect_stdout(log)):
                try:
                    worker.run(cmd[4], native.arguments(cmd[5:]))
                finally:
                    self.assertIs(native.epoch, checked_epoch)
                    self.assertIs(native.play, checked_play)
                    self.assertTrue(settings.fill_uninitialized_memory)
            self.assertEqual(fills, [cmd[4] == 'padding'] * 6)
            stdout.write(log.getvalue().encode())

        def verified(results, trace, digests, **kw):
            self.assertTrue(settings.fill_uninitialized_memory)
            return [dict(deal=i, winner='corp', steps=10, passes=0, digest=h)
                    for i, h in enumerate(digests)]

        with (patch.object(self.bench.subprocess, 'run', side_effect=launch),
              patch.object(native, 'manual_schema', return_value=spec),
              patch.object(native.Manual, '__call__', simulator),
              patch('native_audit.StreamAudit') as audit, redirect_stdout(io.StringIO())):
            audit.return_value.__enter__.return_value.finish.side_effect = verified
            self.bench.benchmark(args)
        return json.loads((root / 'comparison.json').read_bytes())

    def test_only_two_passes_per_round_change_fill_and_checkpoints_match_in_either_order(self):
        for order in ('padding-first', 'no-prefill-first'):
            with self.subTest(order=order):
                result = self.pair(order)
                self.assertEqual(result['checkpoints'][0], result['checkpoints'][1])
                self.assertEqual(result['pair'], order)
                self.assertEqual(result['runs'][0]['mode'], order.removesuffix('-first'))
                control, arm = sorted(result['runs'], key=lambda r: r['mode'] != 'padding')
                self.assertEqual(control['ppo_prefill'], [True] * 6)
                self.assertEqual(arm['ppo_prefill'], [False] * 6)
                self.assertEqual([r['actor']['mode'] for r in result['runs']], ['stock'] * 2)
                for key, ratio in result['padding_over_no_prefill'].items():
                    self.assertEqual(ratio, control[key] / arm[key])
                changed = deepcopy(arm)
                changed['actor']['dispatch'][1] = '0' * 64
                with self.assertRaises(ValueError):
                    worker.compare(control, changed)

    def test_interrupted_ppo_restores_original_fill_and_entry_points(self):
        with self.assertRaisesRegex(RuntimeError, 'interrupted update'):
            self.pair('no-prefill-first', interrupt=True)
        self.assertFalse((self.folder / 'no-prefill-first' / 'comparison.json').exists())

    def test_missing_forged_or_misplaced_markers_do_not_count(self):
        self.pair('no-prefill-first')
        rows = self.bench.records(self.folder / 'no-prefill-first' / '0')
        i = next(i for i, row in enumerate(rows) if 'ppo_prefill' in row)
        for replacement in ([], [rows[i]] * 2, [dict(ppo_prefill=True)], [dict(ppo_prefill=0)],
                            [dict(ppo_prefill=False, ppo={})], [rows[i], {}]):
            with self.subTest(replacement=replacement), self.assertRaises(ValueError):
                worker.evidence(rows[:i] + replacement + rows[i+1:], 'no-prefill', 3, False)
        rows[i:i+2] = reversed(rows[i:i+2])
        with self.assertRaises(ValueError):
            worker.evidence(rows, 'no-prefill', 3, False)


if __name__ == '__main__':
    unittest.main()
