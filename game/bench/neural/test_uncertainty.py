"""Policy clock properties and a paired two-seat PPO update using fixed inputs."""
from contextlib import redirect_stderr
from io import StringIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import native_trial as trial
import test_native_resume as fixture
from learning import Sequence, credit


class ClockTests(unittest.TestCase):
    def inputs(self, last):
        p = [np.array([.5, .5]), np.array([1.]), np.array([.99, .01])]
        menus = [np.log(m).astype(np.float32) for m in p]
        rows = [[0, len(m), move] for m, move in zip(menus, [1, 0, last])]
        return Sequence(rows, 1, [(float(m[row[2]]), v, None)
                                  for m, row, v in zip(menus, rows, [.2, -.7, .1])]), menus

    def test_only_prior_actor_returns_change_independent_of_move_and_forced_rows(self):
        for last in [0, 1]:
            seq, menus = self.inputs(last)
            credit(seq, .8, .95)
            values = seq.returns.copy()
            ordinary = seq.advantages.copy()
            ticks = credit(seq, .8, .95, log_menus=menus)
            np.testing.assert_allclose(ticks, [1., 0., .0396], atol=1e-7)
            np.testing.assert_array_equal(seq.returns, values)
            self.assertEqual(seq.advantages[2], ordinary[2])
            self.assertAlmostEqual(seq.advantages[0], .1 + .9*.8**.0396 - .2)
            self.assertAlmostEqual(ordinary[0], .1 + .9*.8 - .2)
            self.assertAlmostEqual(seq.returns[0], .1 + .9*.95)
            # For balanced menus actor credit is bit-identical too.
            menus[-1] = menus[0]
            seq.behavior[-1] = (float(menus[-1][last]), .1, None)
            credit(seq, .8, .95, log_menus=menus)
            np.testing.assert_array_equal(seq.advantages, ordinary)

    def test_bad_behavior_menu_never_reaches_ppo(self):
        seq, menus = self.inputs(0)
        for bad in [menus[:-1], menus[::-1], [*menus[:2], menus[2][:1]],
                    [*menus[:2], np.array([menus[2][0], -1.])],
                    [*menus[:2], np.array([menus[2][0], np.nan])]]:
            with self.assertRaises(ValueError):
                credit(seq, .8, .95, log_menus=bad)
        with self.assertRaises(ValueError):
            credit(seq, .8, .95, log_menus=menus, pump_spec={'version': 2})


class TrialTests(unittest.TestCase):
    setUp = fixture.NativeResumeTest.setUp
    args = fixture.NativeResumeTest.args
    simulate = fixture.NativeResumeTest.simulate

    def play(self, *args, **kwargs):
        results, paths = fixture.NativeResumeTest.play(self, *args, **kwargs)
        for trajectory in paths:
            for i, (row, _, value, hidden) in enumerate(trajectory):
                n = int(row[1])
                menu = np.full(n, .1 / max(1, n-1))
                menu[0] = .9 if n > 1 else 1.
                logs = np.log(menu).astype(np.float32)
                trajectory[i] = (row, float(logs[row[2]]), value, hidden)
                if kwargs.get('record_menu'):
                    trajectory[i] += (logs,)
        return results, paths

    def test_same_rollout_standard_hash_and_locked_recipe(self):
        def arm(name, *options):
            args = self.args(name, '--resumable', *options)
            with args.output.with_suffix('.log').open('w') as stream:
                with patch.object(native, 'print', create=True,
                                  side_effect=lambda s, **kw: print(s, file=stream)):
                    self.simulate(args)
            return args.output

        control = arm('control')
        clock = arm('clock', '--uncertainty-gae')
        trial.check_prefix(clock, control, 1, identical_updates=False, standard_credit=True)
        with self.assertRaisesRegex(ValueError, 'PPO input'):
            trial.check_prefix(clock, control, 1, identical_updates=False)
        row = next(r for r in trial.records(clock) if 'iteration' in r)
        self.assertEqual(sum(v['decisions'] for v in row['uncertainty_gae'].values()), row['decisions'])
        for v in row['uncertainty_gae'].values():
            self.assertTrue(0 < v['mean_tick'] < 1)
        self.assertNotIn('uncertainty_gae', json.loads((control / 'args.json').read_bytes()))
        checkpoint = clock / '0000.pt'
        self.assertIs(torch.load(checkpoint, weights_only=True)['metadata']['uncertainty_gae'], True)
        with self.assertRaises(ValueError):
            self.simulate(self.args('restart', '--resume', checkpoint, '--resume-sha256', fixture.digest(checkpoint)))

    def test_matched_trial_selection_and_incompatible_options(self):
        for lane in ('scratch', 'imitation'):
            args = trial.arguments(['out', '--' + lane, 'parent', '--past', 'past', '--exe', 'sim',
                                    '--seed', 's', '--deals', 'd', '--uncertainty-gae', lane])
            self.assertEqual(trial.trial_lanes(args), (lane,))
            self.assertEqual(trial.learning_arms(args), {'control': {}, 'uncertainty': {'uncertainty_gae': True}})
        for invalid in (['--pump-gae'], ['--audit-workers', '0'], ['--epochs', '0']):
            with self.assertRaises(SystemExit), redirect_stderr(StringIO()):
                self.args('failed', '--uncertainty-gae', *invalid)


if __name__ == '__main__':
    unittest.main()
