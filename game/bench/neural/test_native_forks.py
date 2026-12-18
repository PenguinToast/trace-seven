"""A learning fork can change its optimizer only after the common first rollout."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

import native
import native_trial as trial

from native_trial import check_prefix


class ForkTests(unittest.TestCase):
    common = ['out', '--scratch', 'parent', '--past', 'past', '--exe', 'exe',
              '--iterations', '2', '--slots', '1', '--seed', 's', '--deals', 'dev', '--device', 'cpu']

    def test_catalogue_selects_one_parent_without_changing_legacy_plans(self):
        dense = trial.arguments(self.common + ['--study', 'scratch'])
        self.assertFalse({'catalogue', 'persistent_audit'} & vars(dense).keys())
        for invalid in (['--catalogue', 'imitation'], ['--catalogue', 'scratch', '--study', 'scratch']):
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments(self.common + invalid)

    def catalogue(self, root, persistent, *, corrupt=False, same=False):
        args = trial.arguments(self.common + ['--catalogue', 'scratch'] +
                               (['--persistent-audit'] if persistent else []))
        args.directory = root / 'study'
        for key in ('scratch', 'past', 'exe'):
            path = root / key
            path.write_text(key)
            setattr(args, key, path)
        pair = [dict(identity=k, cards={}) for k in ('C', 'R')]
        rounds = [dict(seed=f's/{i}/0', games=1, parallel=1, pairs=[pair]) for i in range(2)]
        audit = dict(checked=[dict(deal=0, winner='corp', steps=6)], streamed=True,
                     replayed=[], disputed=[], native_s=1, recovery_s=0, audit_s=1)

        def launch(command, stdout, **kwargs):
            opts = native.arguments(command[4:])
            folder = opts.output
            folder.mkdir()
            saved = dict(vars(opts), checkpoint_sha256=trial.digest(opts.checkpoint),
                         workload_sha256=trial.digest(opts.workload))
            (folder / 'args.json').write_text(json.dumps(saved, default=str))
            variant = getattr(opts, 'catalogue_embedding', False)
            for i, spec in enumerate(rounds):
                f = folder / f'{i:04d}.json'
                f.write_text(json.dumps(dict(spec, forced_passes=True, captions=True)))
                f.with_suffix('.audit.json').write_text(json.dumps(audit))
                f.with_suffix('.choices.json').write_text('[[0]]')
                weights = f'{variant}/{i}'
                if corrupt and i and folder.name == 'embedding-persistent':
                    weights = 'drift'
                f.with_suffix('.pt').write_text(weights)
                row = dict(iteration=i, games=1, corp_wins=1, decisions=3, teacher_free=True,
                           rollout_sha256='ok', behavior_sha256=str(i and variant), total_s=4, epochs_s=[1, 2])
                stdout.write((json.dumps(row)+'\n').encode())

        def load(path, *_):
            meta = dict(games=2, teacher_free=True)
            if path.parent.name == 'embedding':
                meta['catalogue_embedding'] = True
            model = torch.nn.Sequential()
            model.config = {}
            weight = torch.tensor(not same and 'catalogue_embedding' in meta)
            return model, dict(metadata=meta, model={'w': weight})

        with (patch.object(trial, 'schema', return_value={'cardIds': ['C', 'R']}),
              patch.object(trial.subprocess, 'check_output', return_value=json.dumps(dict(rounds=rounds)).encode()),
              patch.object(trial.subprocess, 'run', side_effect=launch),
              patch.object(trial, 'transfer', side_effect=lambda _, dest, *_a: dest.write_bytes(b'anchor')),
              patch.object(trial, 'load', side_effect=load), patch.object(trial, 'contrast', return_value=[]),
              patch.object(trial, 'evaluate_candidate') as evaluate, redirect_stdout(StringIO())):
            trial.run(args)
        self.assertEqual(evaluate.call_count, 1 if same else 2)
        return json.loads((args.directory / 'study.json').read_bytes())

    def test_catalogue_matches_first_behavior_and_all_referee_updates(self):
        with TemporaryDirectory() as tmp:
            plain = self.catalogue(Path(tmp), False, same=True)
            self.assertEqual(plain['treatments'], {'control': {}, 'embedding': {'catalogue_embedding': True}})
            self.assertTrue(plain['identical_weights'])
        with TemporaryDirectory() as tmp:
            paired = self.catalogue(Path(tmp), True)
            self.assertEqual(paired['matched_referee_rounds'], 2)
            self.assertEqual(len(paired['performance']), 4)
            for key, settings in plain['treatments'].items():
                self.assertEqual(paired['treatments'][key + '-persistent'], dict(settings, persistent_audit=True))
                self.assertEqual(paired['performance'][key]['ppo_s'], 6)
        with TemporaryDirectory() as tmp, self.assertRaisesRegex(ValueError, 'checkpoint or optimizer'):
            self.catalogue(Path(tmp), True, corrupt=True)

    def test_different_updates_require_identical_first_behavior_and_repaired_actions(self):
        with TemporaryDirectory() as tmp:
            a, b = [Path(tmp) / name for name in ('control', 'fork')]
            row = dict(iteration=0, rollout_sha256='accepted', behavior_sha256='policy',
                       teacher_free=True, decisions=5)
            for folder in (a, b):
                folder.mkdir()
                (folder / '0000.json').write_text('{}')
                (folder / '0000.choices.json').write_text('[[0,0]]')
                (folder / '0000.audit.json').write_text(json.dumps(dict(checked=[1], replayed=[0], disputed=[])))
                (folder / '0000.pt').write_text(folder.name)
                folder.with_suffix('.log').write_text(json.dumps(row))
            check_prefix(a, b, 1, identical_updates=False)
            with self.assertRaisesRegex(ValueError, 'checkpoint or optimizer'):
                check_prefix(a, b, 1, identical_updates=True)
            with self.assertRaisesRegex(ValueError, 'Rollout or PPO input mismatch'):
                check_prefix(a, b, 2, identical_updates=False)
            b.with_suffix('.log').write_text(json.dumps(dict(row, behavior_sha256='wrong')))
            with self.assertRaisesRegex(ValueError, 'Rollout or PPO input mismatch'):
                check_prefix(a, b, 1, identical_updates=False)
            b.with_suffix('.log').write_text(json.dumps(row))
            (b / '0000.choices.json').write_text('[[0,1]]')
            with self.assertRaisesRegex(ValueError, 'Different schedules or decisions'):
                check_prefix(a, b, 1, identical_updates=False)
