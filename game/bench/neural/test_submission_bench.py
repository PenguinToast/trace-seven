"""Matched PPO timings must change only the named optimization."""
from contextlib import redirect_stderr, redirect_stdout
import io
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import submission_bench as bench
from submission_bench import check_update, phase_totals
import test_native_resume as fixture


class SubmissionTest(unittest.TestCase):
    setUp = fixture.NativeResumeTest.setUp
    args = fixture.NativeResumeTest.args
    play = fixture.NativeResumeTest.play
    simulate = fixture.NativeResumeTest.simulate

    def compare(self, name, *options, corrupt=None):
        # Exercise actual CPU PPO, saves and metrics, substituting tiny audited
        # seats for the two external engines and running each command in-process.
        native = fixture.native
        parent = self.folder / 'parent.pt'
        net = native.Policy(fixture.SPEC, width=16, depth=2, mechanics=True)
        native.save(parent, net, native.native_optimizer(net, .001), 1, teacher_free=True)
        root = self.folder / name
        args = bench.arguments([str(self.workload), str(root), '--lane', 'scratch',
                                '--checkpoint', str(parent), '--transfer', '--exe', __file__,
                                '--parallel', '2', '--catalogue-padding', *options])
        evidence = [dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]

        def launch(cmd, *, stdout, **kwargs):
            worker = native.arguments(cmd[4:])
            log = io.StringIO()
            with redirect_stdout(log):
                native.run(worker)
            stdout.write(log.getvalue().encode())
            if corrupt and worker.output.name == '1':
                corrupt(worker.output)

        spec = dict(fixture.SPEC, profile=native.HISTORY_PROFILE + '-pass')
        with (patch.object(bench.subprocess, 'run', side_effect=launch),
              patch.object(native, 'manual_schema', return_value=spec),
              patch.object(native, 'play', side_effect=self.play),
              patch('native_audit.StreamAudit') as audit, redirect_stdout(io.StringIO())):
            audit.return_value.__enter__.return_value.finish.return_value = evidence
            bench.benchmark(args)
        return json.loads((root / 'comparison.json').read_bytes())

    def test_both_orders_check_every_round_and_measure_dense_over_padding(self):
        for first in ('dense-first', 'padding-first'):
            with self.subTest(first=first):
                report = self.compare(first, '--pair', first, '--seed', '53')
                self.assertEqual((report['pair'], report['seed'], report['iterations']), (first, 53, 3))
                self.assertEqual(report['games_per_run'], 6)
                runs = report['runs']
                self.assertEqual([r['catalogue_padding'] for r in runs],
                                 [first == 'padding-first', first == 'dense-first'])
                dense, padded = sorted(runs, key=lambda row: row['catalogue_padding'])
                for k in ('wall_s', 'iterations_s', 'ppo_s'):
                    self.assertEqual(report['baseline_over_padding'][k], dense[k] / padded[k])
                for i, row in enumerate(runs):
                    arm = self.folder / first / str(i)
                    settings = json.loads((arm / 'args.json').read_bytes())
                    self.assertEqual((settings['seed'], settings['iterations']), (53, 3))
                    self.assertEqual(report['checkpoints'][i], [
                        fixture.digest(arm / f'{j:04d}.pt') for j in range(3)])
                    self.assertEqual(row['iterations_s'], sum(
                        r['total_s'] for r in bench.records(arm) if 'total_s' in r))

    def test_credit_order_keeps_padding_and_matches_every_checkpoint_byte(self):
        for order in ('serial-first', 'overlap-first'):
            with self.subTest(order=order):
                report = self.compare(order, '--credit-order', order)
                self.assertEqual(report['checkpoints'][0], report['checkpoints'][1])
                runs = report['runs']
                self.assertEqual([r['overlap_credit'] for r in runs],
                                 [order == 'overlap-first', order == 'serial-first'])
                self.assertTrue(all(r['catalogue_padding'] and not r['queued'] for r in runs))
                serial, overlap = sorted(runs, key=lambda r: r['overlap_credit'])
                self.assertEqual((serial['early_credit_s'], serial['reused_rounds']), (0, 0))
                self.assertGreater(overlap['early_credit_s'], 0.)
                self.assertEqual(overlap['reused_rounds'], 3)
                for k, ratio in report['serial_over_overlap'].items():
                    self.assertEqual(ratio, serial[k] / overlap[k])

    def test_credit_comparison_fails_on_changed_middle_checkpoint(self):
        def corrupt(folder):
            with (folder / '0001.pt').open('ab') as f:
                f.write(b'changed')
        with self.assertRaisesRegex(ValueError, 'Different checkpoint'):
            self.compare('credit', '--credit-order', 'overlap-first', corrupt=corrupt)
        self.assertFalse((self.folder / 'credit' / 'comparison.json').exists())

    def test_middle_round_continuation_mismatch_prevents_publication(self):
        def change_rng(folder):
            path = folder / '0001.pt'
            state = torch.load(path, map_location='cpu', weights_only=True)
            state['metadata']['resume']['rng']['cpu'][0] ^= 1
            torch.save(state, path)

        with self.assertRaisesRegex(ValueError, 'continuation state'):
            self.compare('changed', '--pair', 'padding-first', corrupt=change_rng)
        self.assertFalse((self.folder / 'changed' / 'comparison.json').exists())

    def test_default_retains_abba_and_legacy_report(self):
        report = self.compare('default')
        self.assertEqual(set(report), {'lane', 'device', 'workload', 'parent', 'simulator',
                                       'games_per_run', 'runs', 'baseline_over_padding'})
        runs = report['runs']
        self.assertEqual([r['catalogue_padding'] for r in runs], [False, True, True, False])
        for i in range(4):
            saved = self.folder / 'default' / str(i) / 'args.json'
            self.assertEqual(json.loads(saved.read_bytes())['seed'], 17)
        for k, ratio in report['baseline_over_padding'].items():
            self.assertEqual(ratio, (runs[0][k]+runs[3][k]) / (runs[1][k]+runs[2][k]))

    def test_pair_requires_padding_and_a_valid_torch_seed(self):
        base = ['work', 'out', '--lane', 'scratch', '--checkpoint', 'parent', '--exe', 'sim']
        for options in (['--pair', 'dense-first'], ['--seed', '0'], ['--seed', str(2**64)]):
            with self.subTest(options=options), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                bench.arguments(base + options)

    def test_padding_checks_weights_moments_and_resumable_recipe(self):
        dense = self.args('baseline', '--resumable')
        padded = self.args('padded', '--resumable', '--catalogue-padding')
        self.simulate(dense)
        self.simulate(padded)
        source = dense.output / '0000.pt'
        candidate = padded.output / '0000.pt'
        check_update(source, candidate, False, catalogue_padding=True)
        with self.assertRaisesRegex(ValueError, 'Unexpected catalogue_padding'):
            check_update(source, candidate, False)
        with self.assertRaisesRegex(ValueError, 'Missing catalogue_padding'):
            check_update(source, source, False, catalogue_padding=True)
        changed = self.folder / 'changed.pt'
        for field in ('recipe', 'model', 'optimizer'):
            with self.subTest(field=field):
                state = torch.load(candidate, map_location='cpu', weights_only=True)
                if field == 'recipe':
                    del state['metadata']['resume']['config']['catalogue_padding']
                elif field == 'model':
                    next(t for t in state['model'].values() if t.is_floating_point()).add_(1.)
                else:
                    next(iter(state['optimizer']['state'].values()))['exp_avg_sq'].add_(1)
                torch.save(state, changed)
                with self.assertRaises(ValueError):
                    check_update(source, changed, False, catalogue_padding=True)

    def test_costs_use_accepted_counts_and_distinct_timing_boundaries(self):
        stats = dict(games=8, decisions=2600, replayed=1, disputed=2,
                     iterations_s=20., wall_s=24.)
        totals = phase_totals(stats, [
            dict(rollout_s=3., credit_s=.1, staging_s=.3, save_s=.6, epochs_s=[2., 3.], peak_MiB=110),
            dict(rollout_s=4., credit_s=.2, staging_s=.4, save_s=.4, epochs_s=[5., 1.], peak_MiB=100)])
        self.assertEqual(totals['epochs_s'], [7., 4.])
        self.assertEqual(totals['ppo_s'], 11.)
        self.assertEqual(totals['rollout_s'], 7.)
        self.assertEqual(totals['peak_MiB'], 110)
        self.assertEqual(totals['wall_games_h'], 1200.)
        self.assertEqual(totals['iteration_games_h'], 1440.)
        self.assertEqual(totals['iteration_decisions_s'], 130.)
