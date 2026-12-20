"""E699 CPU checks for independent staging and authenticated AdamW continuation."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_training as after
import continued_source as previous
import continued_training as trial
from native_resume import start_with_moments


class AfterTraining(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        base = Path(temp.name)
        self.root = base/'new'
        self.enterContext(patch.object(after, 'SOURCE', base/'prior'))
        self.log = after.SOURCE/'ordinary.log'
        self.inputs = dict(a=b'A', b=b'B')
        pins = {a: sha256(buf).hexdigest() for a, buf in self.inputs.items()}
        self.enterContext(patch.object(after, 'PINS', pins))

    def stage(self):
        def build(command):
            self.assertEqual(command[:3], ['bun', 'bench/neural/offline/after_rotation.ts', '--arm'])
            return self.inputs[command[3]]
        with patch.object(trial.subprocess, 'check_output', build):
            trial.stage(self.root, after.CONFIG)

    def test_stage_before_any_checkpoint_but_refuse_changed_bytes_or_extra_treatments(self):
        self.assertFalse(self.log.exists())
        self.stage()
        self.assertEqual((self.root/'a.json').read_bytes(), b'A')
        self.assertFalse((self.root/'parents.json').exists())
        with self.assertRaises(FileNotFoundError):
            after.bind(self.root)
        for flag in ('extend', 'two_step', 'dispatch'):
            with self.assertRaises(ValueError):
                trial.stage(self.root, dict(after.CONFIG, **{flag: True}))
        self.inputs['b'] = b'bad'
        with self.assertRaisesRegex(ValueError, 'registration'):
            self.stage()
        self.assertEqual((self.root/'b.json').read_bytes(), b'B')
        self.assertEqual(trial.schedule(after.ORDINARY).rounds, previous.ROUNDS)

    def evidence(self):
        self.stage()
        self.net = torch.nn.Sequential(*(torch.nn.Linear(1, 1) for _ in range(50)))
        self.net.spec = dict(profile='manual-compact-9-pass')
        self.net.config = {}
        opt = torch.optim.AdamW(self.net.parameters(), lr=3e-6)
        self.net(torch.ones(1, 1)).sum().backward()
        opt.step()
        rounds = previous.ROUNDS
        self.total = dict(games=2*432*rounds, learners={})
        for arm in 'ab':
            endpoint = after.path(arm)
            endpoint.parent.mkdir(parents=True)
            age = previous.PARENTS[arm]['adam_steps'] + 2000
            for slot in opt.state.values():
                slot['step'].fill_(age)
            audit = dict(iteration=rounds-1, seed=f'fresh-689-{arm}/335/0',
                         checked=[dict(deal=i, steps=4, passes=1, winner='runner', digest='b'*64)
                                  for i in range(432)],
                         rollout_sha256='e'*64, behavior_sha256='d'*64)
            saved = dict(next_iteration=rounds, initial_sha256=previous.PARENTS[arm]['checkpoint'],
                         teacher_free=True, workload_sha256=previous.PINS[arm], config=after.recipe(arm),
                         audit=audit)
            meta = dict(resume=saved, teacher_free=True, profile=self.net.spec['profile'],
                        games=432*rounds, carry_adam=True, shared_encoder=True)
            state = dict(step=2*rounds, schema=self.net.spec, config={}, metadata=meta,
                         model=self.net.state_dict(), optimizer=opt.state_dict())
            torch.save(state, endpoint)
            checkpoints = ['0'*64]*(rounds-1) + [trial.training.digest(endpoint)]
            self.total['learners'][arm] = dict(checkpoints=checkpoints, games=432*rounds, final_step=age)
        self.log.write_text(json.dumps(self.total))

    def test_bound_campaign_preserves_parent_order_and_every_optimizer_slot(self):
        self.evidence()
        with patch.object(trial, 'report', return_value=(self.total, None)) as report:
            after.bind(self.root)
            report.assert_called_once_with(after.SOURCE, after.ORDINARY)
        exe = self.root/'a.json'
        with patch.multiple(trial.engine_release, EXE=exe, EXE_SHA256=after.PINS['a']):
            for slot, arm in enumerate('ab'):
                target = self.root/'graph'/(arm+'-graph')
                command = trial.command(self.root, slot, target, after.CONFIG)
                self.assertEqual(command[command.index('--checkpoint')+1], str(after.path(arm)))
                self.assertEqual(command[command.index('--iterations')+1], '144')
                self.assertEqual(command[command.index('--seed')+1], str(after.SEEDS[arm]))
                self.assertIn('--carry-adam', command)
                self.assertNotIn('--two-step-credit', command)
                row = self.total['learners'][arm]
                opt = torch.optim.AdamW(self.net.parameters(), lr=3e-6)
                start_with_moments(self.net, opt, after.path(arm), row['checkpoints'][-1])
                self.assertEqual(len(opt.state), 100)
                self.assertEqual({float(s['step']) for s in opt.state.values()}, {row['final_step']})
        self.log.write_bytes(self.log.read_bytes() + b'\n')
        with self.assertRaisesRegex(ValueError, 'bound'):
            after.parent(after.path('b'), row['checkpoints'][-1])
        with self.assertRaisesRegex(ValueError, 'binding'):
            trial.schedule(after.CONFIG, self.root)
        with patch.object(trial, 'report', return_value=(self.total, None)), self.assertRaisesRegex(ValueError, 'binding'):
            after.bind(self.root)

    def test_reject_changed_report_and_untrusted_checkpoint_even_at_the_expected_path(self):
        self.evidence()
        with patch.object(trial, 'report', return_value=({}, None)), self.assertRaisesRegex(ValueError, 'report'):
            after.bind(self.root)
        self.assertFalse((self.root/'parents.json').exists())
        # Even a direct native fork with no prior controller setup must
        # authenticate the report before consulting the terminal snapshot.
        report = self.enterContext(patch.object(trial, 'report', return_value=(self.total, None)))
        self.assertIsNone(after.parent(after.path('a'), '1'*64))
        report.assert_called_once_with(after.SOURCE, after.ORDINARY)
        row = self.total['learners']['a']
        file = after.path('a')
        old = file.read_bytes()
        file.write_bytes(old + b'X')
        with self.assertRaisesRegex(ValueError, 'parent'):
            after.parent(file, trial.training.digest(file))
        file.write_bytes(old)
        for key in ('initial_sha256', 'workload_sha256', 'teacher_free', 'config', 'audit', 'age'):
            state = torch.load(file, map_location='cpu', weights_only=True)
            saved = state['metadata']['resume']
            if key == 'config':
                saved[key]['two_step_credit'] = True
            elif key == 'audit':
                saved[key]['checked'].pop()
            elif key == 'age':
                state['optimizer']['state'][0]['step'].add_(1)
            else:
                saved[key] = False
            torch.save(state, file)
            row['checkpoints'][-1] = trial.training.digest(file)
            self.log.write_text(json.dumps(self.total))
            with self.subTest(key=key), self.assertRaises(ValueError):
                after.parent(file, row['checkpoints'][-1])
            file.write_bytes(old)


if __name__ == '__main__':
    unittest.main()
