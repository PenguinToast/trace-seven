"""A matched credit fork must reconstruct the ordinary opening, not the changed targets."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as trial


class MatchedOpening(unittest.TestCase):
    def test_self_imitation_preserves_each_seat_history_mass_and_excludes_forced_rows(self):
        import torch
        from learning import clone_weights
        adv = torch.tensor([1., -.5, 99., .5, .1, -.2, 0., 88., 1., 1., 1., 1.], requires_grad=True)
        active = torch.tensor([1., 1., 0., 1., 1., 1., 1., 0., 0., 0., 0., 0.])
        pos = clone_weights(adv, active, 4, 'positive')
        control = clone_weights(adv, active, 4, 'uniform')
        self.assertFalse(pos.requires_grad or control.requires_grad)
        torch.testing.assert_close(pos, torch.tensor([1., 0., 0., .5, .1, 0., 0., 0., 0., 0., 0., 0.]))
        torch.testing.assert_close(control, torch.tensor([.5, .5, 0., .5, *([.1/3]*3), 0., 0., 0., 0., 0.]))
        torch.testing.assert_close(pos.view(-1, 4).sum(1), control.view(-1, 4).sum(1))

    def test_clone_forks_require_exact_ordinary_schedule(self):
        ordinary = dict(dispatch=True, two_step=False)
        for mode in ('uniform', 'positive'):
            config = dict(ordinary, self_clone=mode)
            self.assertEqual(trial.schedule(config), trial.schedule(ordinary))
            for changed in (dict(two_step=True), dict(dispatch=False), dict(extend=True), dict(self_clone='all')):
                with self.assertRaisesRegex(ValueError, 'E686'):
                    trial.schedule(dict(config, **changed))

    def test_queued_fork_trains_once_then_compares_and_readback_only_compares(self):
        from contextlib import redirect_stdout, redirect_stderr
        from io import StringIO
        options = ['fork', '--dispatch', '--self-clone', 'positive', '--compare', 'prior']
        config = dict(dispatch=True, two_step=False, self_clone='positive')
        with patch.object(trial, 'train') as run, patch.object(trial, 'compare', return_value={}) as check, \
                redirect_stdout(StringIO()), redirect_stderr(StringIO()):
            trial.main(options + ['--run'])
            run.assert_called_once_with(Path('fork'), config)
            check.assert_called_once_with(Path('prior'), Path('fork'), config)
            trial.main(options)
            self.assertEqual(check.call_count, 2)
            for invalid in (options + ['--stage'], options[:-1] + ['fork', '--run']):
                with self.assertRaises(SystemExit):
                    trial.main(invalid)
            self.assertEqual(run.call_count, 1)

    def test_runner_credit_cannot_be_confused_with_ordinary_or_both_seats(self):
        from runner_trial import config, plan
        ordinary, runner = config('control'), config('runner')
        both = dict(dispatch=True, two_step=True)
        self.assertEqual(trial.schedule(ordinary), trial.schedule(runner))
        self.assertTrue(set(plan().fingerprints.values()).isdisjoint(trial.schedule(both).fingerprints.values()))
        for choice, expected in ((False, ordinary), (True, both), ('runner', runner), (1, None), (0, None)):
            for mode in (ordinary, runner, both):
                self.assertEqual(trial.matches_credit(dict(two_step_credit=choice), mode), mode == expected)
        for changed in (dict(dispatch=True), dict(extend=False), dict(two_step=1), dict(self_clone='positive')):
            with self.assertRaises(ValueError):
                trial.schedule(dict(runner, **changed))

    def test_match_both_ordinary_inputs_and_reject_changed_audit_or_recipe(self):
        with TemporaryDirectory() as location:
            first, second = [Path(location)/key for key in ('ordinary', 'two_step')]
            details = {}
            for root in (first, second):
                details[root] = {}
                for a in 'ab':
                    folder = root/'graph'/(a+'-graph')
                    folder.mkdir(parents=True)
                    settings = dict(workload=str(root), seed=42, epochs=2)
                    row = dict(iteration=0, teacher_free=True, decisions=9,
                               rollout_sha256='rollout', behavior_sha256='ordinary')
                    if root == second:
                        row.update(baseline_behavior_sha256='ordinary', behavior_sha256='modified')
                        settings['two_step_credit'] = True
                    folder.with_suffix('.log').write_text(json.dumps(row))
                    (folder/'0000.audit.json').write_text(json.dumps(dict(checked=[a], replayed=[], disputed=[])))
                    (folder/'0000.json').write_text(a)
                    (folder/'0000.choices.json').write_text('[[0, 1]]')
                    details[root][a] = dict(checkpoints=[root.name]), [1, 0], settings
            config = dict(dispatch=True, two_step=True)
            with patch.object(trial, 'report', lambda root, _: (root.name, details[root])):
                self.assertEqual(trial.compare(first, second, config),
                                 dict(control='ordinary', two_step='two_step'))
                details[second]['b'][2]['seed'] += 1
                with self.assertRaisesRegex(ValueError, 'shuffle'):
                    trial.compare(first, second, config)
                details[second]['b'][2]['seed'] -= 1
                details[second]['a'][1].reverse()
                with self.assertRaisesRegex(ValueError, 'shuffle'):
                    trial.compare(first, second, config)
                details[second]['a'][1].reverse()
                folder = second/'graph/b-graph'
                audit = folder/'0000.audit.json'
                before = audit.read_bytes()
                audit.write_text(json.dumps(dict(checked=['b'], replayed=[0], disputed=[0])))
                with self.assertRaisesRegex(ValueError, 'audit'):
                    trial.compare(first, second, config)
                audit.write_bytes(before)
                log = folder.with_suffix('.log')
                log.write_text(json.dumps(dict(json.loads(log.read_bytes()), baseline_behavior_sha256='other')))
                with self.assertRaisesRegex(ValueError, 'PPO input mismatch'):
                    trial.compare(first, second, config)
