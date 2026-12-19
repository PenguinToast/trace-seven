"""E344. Use the real CPU learner and matching synthetic seat trajectories."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import native_trial as trial
import test_decision_critic_trial as fixture


class SampleTrial(unittest.TestCase):
    common = fixture.DecisionCriticTrial.common
    prepare = fixture.DecisionCriticTrial.prepare
    play = fixture.DecisionCriticTrial.play
    flags = ['--smoke', '--training-seed', '47', '--current-links', '--catalogue-padding',
             '--overlap-credit', '--persistent-audit', '--packed-rollout', '--defer-hashes',
             '--sample-order', 'control-first']

    def test_exclusive_recipe_and_round_budget(self):
        ordinary = trial.arguments(['out', *self.common, '--adapt', 'scratch'])
        self.assertNotIn('sample_order', vars(ordinary))
        full = [*self.common, '--iterations', '16', *self.flags[1:]]
        args = trial.arguments(['out', *full])
        self.assertEqual(trial.trial_lanes(args), ('scratch',))
        self.assertEqual(trial.learning_arms(args), {'control': {}, 'uniform': {'block_sample': 'uniform'},
                                                     'priority': {'block_sample': 'priority'}})
        for extra in (['--imitation', 'other'], ['--boost-order', 'boost-first'], ['--iterations', '8'],
                      ['--split-cohorts'], ['--smoke']):
            with self.subTest(extra=extra), redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments(['out', *full, *extra])
        for flag in self.flags[3:-2]:
            with self.subTest(flag=flag), redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments(['out', *self.common, *(k for k in self.flags if k != flag)])

    def setup_trial(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        root = self.prepare()
        # The launcher checks the complete pool before taking its smoke subset.
        schedule = json.loads(trial.subprocess.check_output.return_value)
        for spec in schedule['rounds']:
            spec.update(games=432, pairs=spec['pairs'] * 216)
        trial.subprocess.check_output.return_value = json.dumps(schedule).encode()
        return root

    def run_trial(self, root, output, order='control-first', corrupt=None):
        args = trial.arguments([str(root/output), *self.common, *self.flags[:-1], order])
        for name in ('scratch', 'past', 'exe'):
            setattr(args, name, root/getattr(args, name))

        def execute(argv, stdout, **kw):
            worker = native.arguments(argv[4:])
            label = worker.output.name
            self.assertEqual(getattr(worker, 'block_sample', 'control'), label)
            self.assertTrue(worker.ppo_no_prefill and worker.overlap_credit and worker.persistent_audit)
            self.assertEqual(worker.lr, 3e-6)
            self.assertFalse(hasattr(worker, 'conversion_rounds'))
            with redirect_stdout(StringIO()) as buf:
                native.run(worker)
            rows = [json.loads(line) for line in buf.getvalue().splitlines()]
            if corrupt:
                corrupt(worker.output, rows)
            for row in rows:
                stdout.write((json.dumps(row)+'\n').encode())

        with patch.object(trial.subprocess, 'run', side_effect=execute):
            trial.run(args)
        return json.loads((args.directory/'study.json').read_bytes())

    def test_both_orders_real_sampled_updates_and_all_contrasts(self):
        root = self.setup_trial()
        normal = self.run_trial(root, 'out')
        (root/'out').rename(root/'first')  # Preserve checkpoint source paths.
        reverse = self.run_trial(root, 'out', 'priority-first')
        self.assertEqual(normal['checkpoints'], reverse['checkpoints'])
        for report, names in [(normal, ['control', 'uniform', 'priority']),
                              (reverse, ['priority', 'uniform', 'control'])]:
            self.assertEqual(list(report['treatments']), names)
            self.assertEqual(list(report['performance']), names)
            pairs = [('full', 'direct')] + [(k, arm) for arm in names for k in ('full', 'direct')]
            pairs += [('control', 'uniform'), ('control', 'priority'), ('uniform', 'priority')]
            self.assertEqual([(c['before'], c['treatment']) for c in report['comparisons']], pairs)
            stats = report['performance']
            for name in names[1:]:
                self.assertEqual(stats[name]['decisions'], stats[names[0]]['decisions'])
            for name in ('uniform', 'priority'):
                self.assertEqual(len(stats[name]['epoch2']), 2)
                for sample, control in zip(stats[name]['epoch2'], stats['control']['epoch2'], strict=True):
                    self.assertLess(sample['choices'], control['choices'])
        self.assertEqual([(c.args[1], c.args[3]) for c in self.panels.call_args_list[5:]],
                         [('full', 'full'), ('direct', 'v9-pass'), ('priority-after', 'v9-pass'),
                          ('uniform-after', 'v9-pass'), ('control-after', 'v9-pass')])

    def test_reject_changed_opening_wrong_mode_and_sampling_in_control(self):
        root = self.setup_trial()

        def corrupt(folder, rows):
            if fault == 'metadata' and folder.name == 'priority':
                file = folder/'0001.pt'
                state = torch.load(file, weights_only=True)
                state['metadata']['block_sample'] = 'uniform'
                torch.save(state, file)
            if fault == 'credit' and folder.name == 'uniform':
                opening = next(r for r in rows if 'iteration' in r)
                opening['baseline_behavior_sha256'] = opening['behavior_sha256']
                opening['behavior_sha256'] = '0'*64
            if fault == 'control' and folder.name == 'control':
                next(r['ppo'] for r in rows if 'ppo' in r)['block_sample'] = {}

        for fault, reason in [('metadata', 'treatment'), ('credit', 'PPO input'), ('control', 'ordinary PPO')]:
            with self.subTest(fault=fault), self.assertRaisesRegex(ValueError, reason):
                self.run_trial(root, fault, 'priority-first', corrupt)
            self.assertFalse((root/fault/'study.json').exists())


if __name__ == '__main__':
    unittest.main()
