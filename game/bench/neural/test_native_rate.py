"""Real CPU updates with synthetic rollout, verifier and paired development fixtures."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import native_audit
import native_trial as trial
from test_belief_loss import SPEC
from test_native_adapt import panel
import test_queue_native


class ScratchRateTest(unittest.TestCase):
    common = ['result', '--scratch', 'source', '--past', 'past', '--exe', 'exe',
              '--seed', 'train', '--deals', 'dev', '--device', 'cpu', '--run-history',
              '--iterations', '2', '--slots', '2', '--games', '6']

    def test_scratch_only_without_changing_other_plans(self):
        self.assertNotIn('rate', vars(trial.arguments(self.common + ['--study', 'scratch'])))
        for flags, expected in ((['--adapt', 'scratch'], ()),
                                (['--imitation', 'other'], ()),
                                (['--study', 'scratch'], ('control', 'no-mechanics', 'attention')),
                                (['--reuse', 'scratch', '--iterations', '4'], ('control', 'single')),
                                (['--catalogue', 'scratch', '--persistent-audit'], ('control', 'embedding'))):
            self.assertEqual(tuple(trial.learning_arms(trial.arguments(self.common + flags))), expected)
        for extra in (['--rate', 'imitation', '--imitation', 'other'],
                      ['--rate', 'scratch', '--catalogue', 'scratch']):
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments(self.common + extra)

    def test_paired_rate_study(self):
        self.seen = []
        args = trial.arguments(self.common + ['--rate', 'scratch'])
        root = Path(self.enterContext(TemporaryDirectory()))
        args.directory = root / 'out'
        args.exe = root / 'sim'
        args.exe.write_bytes(b'fixture')
        self.enterContext(torch.random.fork_rng(devices=[]))
        torch.manual_seed(27)
        for name in ('scratch', 'past'):
            net = native.Policy(SPEC, width=16, depth=2, mechanics=True)
            path = root / f'{name}.pt'
            native.save(path, net, native.native_optimizer(net, .001), 0, teacher_free=name == 'scratch')
            setattr(args, name, path)
        pair = [dict(identity=c, cards={SPEC['cardIds'][2]: 1}) for c in SPEC['cardIds'][:2]]
        schedule = dict(rounds=[dict(seed=f'train/{n}/0', games=2, parallel=2, pairs=[pair, pair]) for n in range(2)])
        self.enterContext(patch.object(trial, 'schema', return_value=SPEC))
        self.enterContext(patch.object(native, 'schema', return_value=SPEC))
        self.enterContext(patch.object(trial.subprocess, 'check_output', return_value=json.dumps(schedule).encode()))
        self.enterContext(patch.object(native, 'play', side_effect=self.play))
        audit = self.enterContext(patch.object(native_audit, 'StreamAudit'))
        audit.return_value.__enter__.return_value.finish.return_value = [
            dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]

        def launch(command, stdout, **kwargs):
            buf = StringIO()
            with redirect_stdout(buf):
                native.run(native.arguments(command[4:]))
            stdout.write(buf.getvalue().encode())

        def evaluate(options, name, path, arm):
            return panel(arm, trial.digest(path), loss=name == 'higher-after')

        with (patch.object(trial.subprocess, 'run', side_effect=launch),
              patch.object(trial, 'evaluate_candidate', side_effect=evaluate), redirect_stdout(StringIO())):
            trial.run(args)
        report = json.loads((args.directory / 'study.json').read_bytes())
        self.assertEqual(report['treatments'], {'control': {'lr': 3e-6}, 'higher': {'lr': 1e-5}})
        self.assertEqual(set(report['checkpoints']), {'full', 'direct', 'control', 'higher'})
        self.assertEqual(len(set(report['checkpoints'].values())), 4)
        self.assertEqual(self.seen[:2], self.seen[2:])
        for name, rate in [('control', 3e-6), ('higher', 1e-5)]:
            folder = args.directory / name
            state = torch.load(folder / '0001.pt', map_location='cpu', weights_only=True)
            self.assertEqual(state['optimizer']['param_groups'][0]['lr'], rate)
            epochs = [row['ppo'] for row in trial.records(folder) if 'ppo' in row]
            logged = report['performance'][name]['epoch2']
            self.assertEqual(len(logged), 2)
            for i, metrics in enumerate(logged):
                self.assertEqual(metrics['iteration'], i)
                for key in ('behavior_kl', 'clip_fraction', 'entropy', 'choices'):
                    self.assertEqual(metrics[key], epochs[2*i+1][key])
            with self.assertRaisesRegex(ValueError, 'rate'):
                trial.rate_diagnostics(folder, dict(lr=.1, epochs=2), state, .1, 2)
        contrasts = report['comparisons']
        self.assertEqual([(c['before'], c['treatment']) for c in contrasts],
                         [('full', 'direct'), ('full', 'control'), ('direct', 'control'),
                          ('full', 'higher'), ('direct', 'higher'), ('control', 'higher')])
        for change in contrasts:
            for seat in trial.SIDES:
                sizes = {r['opponent']: r['games'] for r in change['rows'] if r['seat'] == seat}
                self.assertEqual((sizes['transfer'], sizes['hard']), (18, 6))

    play = test_queue_native.QueueNativeTest.play
