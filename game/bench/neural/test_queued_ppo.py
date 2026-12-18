"""Queued PPO keeps native optimizer and restart semantics, or aborts the worker."""
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import random
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
from resident import Resident
from submission_bench import check_update
from test_belief_loss import SPEC, learner, seat
import test_native_resume as fixture


class QueuedTest(unittest.TestCase):
    # Use the same audited synthetic seats, real PPO and AdamW as the restart tests.
    setUp = fixture.NativeResumeTest.setUp
    play = fixture.NativeResumeTest.play
    simulate = fixture.NativeResumeTest.simulate
    assert_identical = fixture.NativeResumeTest.assert_identical

    def args(self, name, *options):
        # Eight recurrent blocks of length three, including four two-row
        # tails. Each epoch has minibatches of three, three and two blocks.
        return fixture.NativeResumeTest.args(self, name, '--batch', '9', *options)

    def test_audited_rollouts_epochs_and_restart_are_exact(self):
        original = native.epoch
        reports = []

        def record(*a, **kw):
            reports.append(original(*a, **kw))
            return reports[-1]

        plain = self.args('plain', '--resumable')
        queued = self.args('queued', '--resumable', '--queued-ppo')
        with patch.object(native, 'epoch', side_effect=record):
            self.simulate(plain)
            self.simulate(queued)
        self.assertEqual(len(reports), 12)
        self.assertEqual(reports[:6], reports[6:])
        self.assertEqual(self.seen[:3], self.seen[3:])
        for i in range(3):
            file = f'{i:04d}.pt'
            check_update(plain.output/file, queued.output/file, True)
            a, b = [torch.load(run.output/file, map_location='cpu', weights_only=True) for run in (plain, queued)]
            for field in [b['metadata'], b['metadata']['resume']['config']]:
                self.assertIs(field.pop('queued_ppo'), True)
            self.assert_identical(a, b)
        self.assertNotIn('queued_ppo', json.loads((plain.output/'args.json').read_text()))
        first = queued.output/'0000.pt'
        restart = ('--resume', first, '--resume-sha256', fixture.digest(first))
        with self.assertRaisesRegex(ValueError, 'recipe'):
            self.simulate(self.args('invalid', *restart))
        restored = self.args('restored', *restart, '--queued-ppo')
        self.simulate(restored)
        final = [torch.load(run.output/'0002.pt', map_location='cpu', weights_only=True)
                 for run in (queued, restored)]
        self.assert_identical(*final)

    def test_timing_comparison_rejects_optimizer_drift_even_with_identical_weights(self):
        plain = self.args('baseline', '--resumable')
        self.simulate(plain)
        source = plain.output/'0000.pt'
        changed = plain.output/'different.pt'
        state = torch.load(source, map_location='cpu', weights_only=True)
        # A timing mirror must preserve the optimizer's next step too.
        next(iter(state['optimizer']['state'].values()))['exp_avg'].add_(1)
        torch.save(state, changed)
        with self.assertRaisesRegex(ValueError, 'Changed update'):
            check_update(source, changed, False)
        with self.assertRaisesRegex(ValueError, 'Missing queued'):
            check_update(source, source, True)

    def test_bad_early_norm_cannot_publish_even_if_later_norms_are_finite(self):
        real = torch.nn.utils.clip_grad_norm_
        calls = 0

        def bad_once(*args, **kw):
            nonlocal calls
            calls += 1
            norm = real(*args, **kw)
            return torch.full_like(norm, float('inf')) if calls == 7 else norm

        args = self.args('failed', '--resumable', '--queued-ppo')
        with patch.object(torch.nn.utils, 'clip_grad_norm_', side_effect=bad_once), \
                self.assertRaisesRegex(RuntimeError, 'gradient norm'):
            self.simulate(args)
        self.assertEqual(len(self.seen), 2)
        self.assertTrue((args.output/'0001.audit.json').exists())
        self.assertEqual(list(args.output.glob('*.pt')), [args.output/'0000.pt'])
        self.assertFalse(list(args.output.glob('*.partial')))

    def test_bad_last_adam_moment_cannot_publish_with_finite_gradient_norms(self):
        real = torch.optim.AdamW.step
        calls = 0

        def poison(opt):
            nonlocal calls
            real(opt)
            calls += 1
            if calls == 6:
                next(iter(opt.state.values()))['exp_avg'].fill_(float('nan'))

        with patch.object(torch.optim.AdamW, 'step', new=poison), patch.object(native, 'save') as save, \
                self.assertRaisesRegex(RuntimeError, 'optimizer state'):
            self.simulate(self.args('poison', '--queued-ppo'))
        self.assertEqual(len(self.seen), 1)
        save.assert_not_called()

    def test_long_epoch_crosses_norm_windows_without_non_json_progress(self):
        # Native consumers parse every stdout line as an update record.
        args = self.args('long', '--queued-ppo', '--batch', '3')
        net, opt = learner()
        seqs = [seat(i % 2, labels=False) for i in range(126)]
        cache = Resident(seqs, SPEC, args.length, 'cpu', beliefs=False)
        with redirect_stdout(io.StringIO()) as output:
            result = native.epoch(net, opt, seqs, args, random.Random(5), rl=True, resident=cache)
        self.assertEqual(result['steps'], 630)
        self.assertEqual(output.getvalue(), '')

    def test_requires_audited_ordinary_resident_ppo(self):
        base = ['workload', 'output', '--queued-ppo', '--resident', '--epochs', '1', '--audit-workers', '1']
        for args in (base[:3]+base[4:], base[:-2], base+['--pack-readout'], base+['--epochs', '0']):
            with self.subTest(args=args), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                native.arguments(args)
