"""Only referee-approved trajectories can enter resident PPO or a checkpoint."""
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import resident
from test_belief_loss import SPEC, seat


class OverlapCreditTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.workload = self.folder / 'workload.json'
        self.workload.write_text(json.dumps(dict(seed='overlap', games=2, parallel=2,
                                                 pairs=[[{}, {}], [{}, {}]])))

    def args(self, name, *options):
        return native.arguments([str(self.workload), str(self.folder / name),
                                 '--epochs', '2', '--length', '3', '--batch', '6',
                                 '--width', '16', '--depth', '2', '--resident', '--resumable',
                                 '--audit-workers', '2', '--forced-passes', '--captions', *options])

    def exercise(self, name, *, overlap=True, dispute=False, retire=False, joint=False,
                 refuse=False, provisional_error=None):
        flags = ['--stream-audit', '--repair-mismatches']
        if overlap:
            flags.append('--overlap-credit')
        if joint:
            flags.append('--joint-recovery')
        args = self.args(name, *flags)
        events = []

        def play(settings, jobs, networks, *, simulator, **kwargs):
            retry = simulator.retry is not None
            if retry:
                self.assertEqual(simulator.retry, [1])
                events.append('retry')
            results, paths, simulator.trace, simulator.digests = [], [], [], []
            for i, job in enumerate(jobs):
                deal = job['index']
                missing = retire and deal == 1 and not retry
                # The referee retry changes observations, choices, passes and
                # the winner. Retaining provisional credit for either seat fails.
                passes = 1 + int(retry)
                winner = None if missing else 'runner' if retry else 'corp'
                results.append(dict(i=i, steps=(1 if missing else 10) + passes,
                                    winner=winner, forced_passes=passes))
                simulator.digests.append(('c' if retry else 'ab'[deal]) * 64)
                if missing:
                    simulator.trace.append([0])
                    continue
                pair = [seat(side, labels=False) for side in (0, 1)]
                for seq in pair:
                    seq.rows[0][9] = 2 if retry else deal
                    seq.rows[0][2] = int(retry)
                    seq.rows[-1][3] = -seq.result if retry else seq.result
                    paths.append([(row, *h) for row, h in zip(seq.rows, seq.behavior, strict=True)])
                simulator.trace.append([int(row[2]) for rows in zip(*(s.rows for s in pair)) for row in rows])
            return results, paths

        def finish(results, choices, digests, *, repair, retired):
            events.append('finish')
            self.assertEqual(list(retired), [1] if retire and joint else [])
            if dispute or retired:
                repair({1: dict(deal=1, mismatch=0)} if dispute else {})
            if refuse:
                raise ValueError('referee refused')
            rows = [dict(deal=i, winner=r['winner'], steps=r['steps'],
                         passes=r['forced_passes'], digest=digests[i]) for i, r in enumerate(results)]
            events.append('accepted')
            return rows

        original_credit = native.credit

        def credit(seq, *a, **kw):
            events.append(int(seq.rows[0][9]))
            if provisional_error and len(events) == 3:
                raise provisional_error('invalid provisional seat')
            return original_credit(seq, *a, **kw)

        def record(event, fn):
            def invoke(*a, **kw):
                events.append(event)
                return fn(*a, **kw)
            return invoke

        out = io.StringIO()
        with patch.object(native, 'manual_schema', return_value=dict(SPEC, profile=native.TEXT_PROFILE + '-pass')), \
                patch.object(native, 'play', side_effect=play), patch('native_audit.StreamAudit') as stream, \
                patch.object(native, 'credit', credit), patch.object(native, 'epoch', record('ppo', native.epoch)), \
                patch.object(resident, 'Resident', record('stage', resident.Resident)), \
                patch.object(native, 'save', record('save', native.save)), redirect_stdout(out):
            stream.return_value.__enter__.return_value.finish.side_effect = finish
            if refuse:
                with self.assertRaisesRegex(ValueError, 'referee refused'):
                    native.run(args)
                self.assertFalse(list(args.output.glob('*.pt')))
                self.assertFalse((args.output / '0000.audit.json').exists())
                self.assertNotIn('rollout_sha256', out.getvalue())
                return events
            native.run(args)

        self.assertEqual(events[-4:], ['stage', 'ppo', 'ppo', 'save'])
        log = [json.loads(line) for line in out.getvalue().splitlines()]
        timing, = [r for r in log if 'total_s' in r]
        if overlap:
            self.assertIs(timing['reused_credit'], not (dispute or retire or provisional_error))
            self.assertGreaterEqual(timing['credit_s'], timing['early_credit_s'])
            if retire:
                self.assertEqual(timing['early_credit_s'], 0)
        else:
            self.assertNotIn('early_credit_s', timing)
            self.assertNotIn('reused_credit', timing)
        rollout, = [r for r in log if 'rollout_sha256' in r]
        rollout.pop('decisions_per_second')
        self.assertEqual(rollout['forced_passes'], 2 + int(dispute or retire))
        self.assertEqual(rollout['corp_wins'], 2 - int(dispute or retire))
        ppo = [r['ppo'] for r in log if 'ppo' in r]
        self.assertEqual(len(ppo), 2)
        saved = torch.load(args.output / '0000.pt', map_location='cpu', weights_only=True)
        resume = saved['metadata']['resume']
        for key in ('rollout_sha256', 'behavior_sha256'):
            self.assertEqual(resume['audit'][key], rollout[key])
        self.assertNotIn('overlap_credit', resume['config'])
        self.assertNotIn('overlap_credit', saved['metadata'])
        return events[:-4], (rollout, ppo, saved)

    def assert_identical(self, trial, control):
        if isinstance(control, dict):
            self.assertEqual(trial.keys(), control.keys())
            for key in control:
                self.assert_identical(trial[key], control[key])
        elif isinstance(control, (list, tuple)):
            for a, b in zip(trial, control, strict=True):
                self.assert_identical(a, b)
        elif isinstance(control, torch.Tensor):
            torch.testing.assert_close(trial, control, rtol=0, atol=0)
        else:
            self.assertEqual(trial, control)

    def test_clean_overlap_and_repair_match_audited_first_ppo_exactly(self):
        for dispute in (False, True):
            with self.subTest(dispute=dispute):
                ordinary, control = self.exercise(f'control-{dispute}', overlap=False, dispute=dispute)
                early, trial = self.exercise(f'trial-{dispute}', dispute=dispute)
                if dispute:
                    self.assertEqual(ordinary, ['finish', 'retry', 'accepted', 0, 0, 2, 2])
                    self.assertEqual(early, [0, 0, 1, 1, *ordinary])
                else:
                    self.assertEqual(ordinary, ['finish', 'accepted', 0, 0, 1, 1])
                    self.assertEqual(early, [0, 0, 1, 1, 'finish', 'accepted'])
                self.assert_identical(trial, control)

    def test_original_retirement_disables_overlap_even_after_an_early_retry(self):
        for joint in (False, True):
            with self.subTest(joint=joint):
                events, _ = self.exercise(f'retired-{joint}', retire=True, joint=joint)
                start = ['finish', 'retry'] if joint else ['retry', 'finish']
                self.assertEqual(events, [*start, 'accepted', 0, 0, 2, 2])

    def test_partial_credit_error_defers_to_referee_then_restarts_from_first_seat(self):
        _, control = self.exercise('control', overlap=False)
        for error in (IndexError, ValueError):
            with self.subTest(error=error):
                events, trial = self.exercise(error.__name__, provisional_error=error)
                self.assertEqual(events, [0, 0, 1, 'finish', 'accepted', 0, 0, 1, 1])
                self.assert_identical(trial, control)

    def test_refusal_blocks_staging_ppo_and_publication(self):
        self.assertEqual(self.exercise('rejected', refuse=True), [0, 0, 1, 1, 'finish'])
        self.assertEqual(self.exercise('second', refuse=True, dispute=True, provisional_error=ValueError),
                         [0, 0, 1, 'finish', 'retry'])

    def test_overlap_requires_streaming_audit(self):
        with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            self.args('missing-stream', '--overlap-credit')
