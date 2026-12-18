"""Exercise the combined worker with CPU sampling, resident PPO and AdamW."""
from contextlib import redirect_stdout
from copy import deepcopy
import io
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import combined_bench as worker
import native
import resident
import test_native_resume as fixture
from test_segment_bench import simulator


class CombinedTest(unittest.TestCase):
    args = fixture.NativeResumeTest.args

    def setUp(self):
        fixture.NativeResumeTest.setUp(self)
        self.settings = torch.utils.deterministic
        self.addCleanup(setattr, self.settings, 'fill_uninitialized_memory',
                        self.settings.fill_uninitialized_memory)
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        self.settings.fill_uninitialized_memory = True

    def options(self, mode):
        return self.args(mode, '--parallel', '2', '--run-history', '--packed-rollout',
                         '--stream-audit', '--persistent-audit', '--repair-mismatches',
                         '--defer-hashes', '--resumable', '--overlap-credit', '--catalogue-padding')

    def collect(self, mode, *, interrupt=False):
        args = self.options(mode)
        spec = dict(fixture.SPEC, profile=native.history_profile(False, False, False) + '-pass')
        play, epoch, save, cache = native.play, native.epoch, native.save, resident.Resident
        calls = []

        def checked_epoch(*a, **kw):
            self.assertTrue(torch.are_deterministic_algorithms_enabled())
            self.assertFalse(torch.is_deterministic_algorithms_warn_only_enabled())
            self.assertFalse(self.settings.fill_uninitialized_memory)
            calls.append('epoch')
            if interrupt:
                raise RuntimeError('interrupted PPO')
            return epoch(*a, **kw)

        def outside(func):
            def checked(*a, **kw):
                self.assertTrue(self.settings.fill_uninitialized_memory)
                return func(*a, **kw)
            return checked

        def verified(results, trace, digests, **kw):
            return [dict(deal=i, winner='corp', steps=10, passes=0, digest=h)
                    for i, h in enumerate(digests)]

        log = io.StringIO()
        with (patch.object(native, 'manual_schema', return_value=spec),
              patch.object(native.Manual, '__call__', simulator),
              patch('native_audit.StreamAudit') as audit, patch.object(native, 'play', outside(play)),
              patch.object(native, 'save', outside(save)), patch.object(native, 'epoch', checked_epoch),
              redirect_stdout(log)):
            audit.return_value.__enter__.return_value.finish.side_effect = outside(verified)
            try:
                worker.run(mode, args)
            finally:
                self.assertIs(native.epoch, checked_epoch)
                self.assertIs(resident.Resident, cache)
                self.assertTrue(self.settings.fill_uninitialized_memory)
        self.assertEqual(len(calls), 6)
        return [json.loads(line) for line in log.getvalue().splitlines()]

    def test_only_segmented_backward_differs_and_checkpoint_bytes_match(self):
        self.assertEqual(worker.MODES, ('no-prefill', 'combined'))
        rows = [self.collect(mode) for mode in worker.MODES]
        base, trial = [worker.evidence(r, m, 3, False) for r, m in zip(rows, worker.MODES)]
        self.assertEqual(base['ppo_prefill'], [False] * 6)
        self.assertEqual(trial['ppo_prefill'], base['ppo_prefill'])
        self.assertEqual(base['catalogue_reads'], [])
        self.assertEqual(len(trial['catalogue_reads']), 6)
        metrics = [[r['ppo'] for r in run if 'ppo' in r] for run in rows]
        self.assertEqual(*metrics)
        for i in range(3):
            hashes = [fixture.digest(self.folder / mode / f'{i:04d}.pt') for mode in worker.MODES]
            self.assertEqual(*hashes)
        worker.compare(base, trial)
        worker.compare(trial, base)
        for changed in (base, dict(trial, catalogue_padding=False), dict(trial, ppo_prefill=[False]),
                        dict(trial, graph_activity=[{}]), dict(trial, catalogue_reads=[])):
            with self.assertRaises(ValueError):
                worker.compare(base, changed)

    def test_require_prefill_then_catalogue_then_metric_on_every_pass(self):
        rows = self.collect('combined')
        i = max(i for i, row in enumerate(rows) if 'ppo_prefill' in row)
        marker, reads = rows[i:i+2]
        corrupt = deepcopy(reads)
        corrupt['catalogue_reads']['actions']['segmented'] = -1
        for pair in ([reads], [marker], [reads, marker], [marker, marker, reads],
                     [dict(ppo_prefill=0), reads], [dict(ppo_prefill=True), reads],
                     [marker, dict(reads, extra=True)], [marker, corrupt]):
            with self.subTest(pair=pair), self.assertRaises(ValueError):
                worker.evidence(rows[:i] + pair + rows[i+2:], 'combined', 3, False)
        with self.assertRaises(ValueError):
            worker.evidence(rows, 'no-prefill', 3, False)

    def test_interrupted_epochs_restore_flags_and_staging(self):
        for mode in worker.MODES:
            with self.subTest(mode=mode), self.assertRaisesRegex(RuntimeError, 'interrupted PPO'):
                self.collect(mode, interrupt=True)

    def test_reject_nonstock_settings_before_training(self):
        for mode in ('padding', 'segment'):
            with self.assertRaises(ValueError):
                worker.run(mode, self.options(mode))
        for key in ('catalogue_padding', 'overlap_credit', 'repair_mismatches'):
            args = self.options('combined')
            setattr(args, key, False)
            with self.subTest(key=key), self.assertRaises(ValueError):
                worker.run('combined', args)
        self.settings.fill_uninitialized_memory = False
        with self.assertRaisesRegex(RuntimeError, 'prefill'):
            worker.run('no-prefill', self.options('no-prefill'))
        self.assertFalse(self.settings.fill_uninitialized_memory)


if __name__ == '__main__':
    unittest.main()
