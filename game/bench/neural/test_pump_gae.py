"""Changing the actor's clock must preserve every recorded decision."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scale
import train
from arena import Trajectory
from learning import Sequence, credit, pump_advantage, pump_window
from model import load
from ready import training_identity


SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36), cardIds=['cleaver'])


def menu(*kinds, side=1, phase=0, chosen=0, spec=SPEC):
    dims = spec['dimensions']
    start = 52 + 2 * dims['board']
    row = np.zeros(start + len(kinds) * dims['actions'] + 2, np.int16)
    row[:5] = [2, len(kinds), chosen, 0, side]
    row[4 + 24] = phase
    row[52:54] = [1, 2]
    row[52 + dims['board']:54 + dims['board']] = [1, 13]
    actions = row[start:-2].reshape(len(kinds), -1)
    actions[:, 1] = kinds
    actions[:, 20] = actions[:, 1] == 10
    row[-2:] = -1
    return row


def runner():
    rows = [menu(1, 3), menu(12, 10, 10), menu(12), menu(10, 12, phase=9),
            menu(10, 12, phase=10), menu(12)]
    rows[-1][3] = 1
    old = [(-np.log(row[1]), value, np.zeros(16, np.float32))
           for row, value in zip(rows, [0., .25, -.5, -.25, .5, .75], strict=True)]
    return Sequence(rows, 1, old)


class PumpCreditTest(unittest.TestCase):
    def test_only_projected_runner_pumps_and_one_continue_outside_encounters(self):
        for spec in (SPEC, dict(version=1, dimensions=dict(state=48, board=20, actions=24))):
            dims = spec['dimensions']
            row = menu(10, 12, 10, phase=11, spec=spec)
            self.assertTrue(pump_window(row, dims))
            # Neither the selected action, terminal result nor hidden labels are inputs.
            row[2:4], row[-2:] = [1, -1], [1, 0]
            self.assertTrue(pump_window(row, dims))
            row[52 + 2 * dims['board'] + 20] = 0  # dynamic, but not a projected pump
            self.assertFalse(pump_window(row, dims))
            for kinds, kwargs in [((12,), {}), ((10, 10), {}), ((12, 10, 12), {}),
                                  ((10, 12, 14), {}), ((10, 12), dict(side=0)), ((12, 10), dict(phase=10))]:
                self.assertFalse(pump_window(menu(*kinds, spec=spec, **kwargs), dims))

    def test_two_windows_forward_full_credit_and_keep_their_own_actor_terms(self):
        seq = runner()
        original = [row.copy() for row in seq.rows]
        self.assertIsNone(credit(seq, .5, .75))
        np.testing.assert_array_equal(seq.advantages, [.25, 0., .75, 1., .5, .25])
        targets = seq.returns.copy()
        windows = credit(seq, .5, .75, pump_spec=SPEC)
        np.testing.assert_array_equal(windows, [False, True, False, True, False, False])
        np.testing.assert_array_equal(seq.advantages, [.75, .5, 1.25, 1., .5, .25])
        np.testing.assert_array_equal(seq.returns, targets)
        self.assertEqual(pump_advantage([(seq, windows)]),
                         dict(eligible=dict(count=2, rms=.790569), other=dict(count=2, rms=.637377)))
        for row, initial in zip(seq.rows, original, strict=True):
            np.testing.assert_array_equal(row, initial)
        credit(seq, 1., .75)
        full = seq.advantages.copy()
        credit(seq, 1., .75, pump_spec=SPEC)
        np.testing.assert_array_equal(seq.advantages, full)

    def test_trainer_preserves_inputs_critic_and_actor_counts_across_arms(self):
        seq = runner()
        trajectory = Trajectory(0)
        trajectory.extend((r, *old) for r, old in zip(seq.rows, seq.behavior, strict=True))
        results = [dict(winner='runner', reason='points', points=[4, 7])]
        with TemporaryDirectory() as tmp, patch.object(train, 'schema', return_value=SPEC), \
                patch.object(train, 'play', return_value=(results, [trajectory])), \
                patch.object(torch.cuda, 'is_available', return_value=False):
            def trial(enabled):
                path = Path(tmp) / f'{enabled}.pt'
                args = train.arguments(['ppo', '--output', str(path), '--device', 'cpu', '--profile',
                                        '--width', '16', '--depth', '1', '--games', '1', '--epochs', '1',
                                        '--gae', '.5', '--value-lambda', '.95'] + (['--pump-gae'] if enabled else []))
                self.assertEqual('pump_gae' in vars(args), enabled)
                with patch.object(train, 'report') as report:
                    train.main(args)
                records = [call.kwargs for call in report.call_args_list]
                lines = [json.dumps(r) for r in records]
                block = scale.stats(lines, .5, enabled)
                self.assertEqual(block['last']['choices'], 4)
                self.assertEqual('pump_advantage' in block, enabled)
                if enabled:
                    self.assertEqual(block['pump_advantage'][0]['eligible']['count'], 2)
                with self.assertRaisesRegex(RuntimeError, 'pump credit'):
                    scale.stats(lines, .5, not enabled)
                _, state = load(path, SPEC, 'cpu')
                self.assertEqual(state['metadata'].get('pump_gae', False), enabled)
                self.assertEqual(state['metadata'].get('used_pump_gae', False), enabled)
                sha = next(r['rollout_sha256'] for r in records if 'rollout_sha256' in r)
                return training_identity(args), sha, state['config'], block['last']

            base, changed = trial(False), trial(True)
            self.assertNotEqual(base[0], changed[0])  # reject dispatch replay with a changed clock
            self.assertEqual(base[1:3], changed[1:3])
            self.assertEqual(base[3]['value_mse'], changed[3]['value_mse'])
            self.assertNotEqual(base[3]['policy_loss'], changed[3]['policy_loss'])


if __name__ == '__main__':
    unittest.main()
