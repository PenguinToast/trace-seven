"""Exercise restart with real PPO and AdamW but tiny in-memory audited seats."""
from contextlib import redirect_stderr, redirect_stdout
import hashlib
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
from test_belief_loss import SPEC, seat


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class NativeResumeTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.workload = self.folder / 'workload.json'
        self.workload.write_text(json.dumps(dict(rounds=[
            dict(seed=f'episode/{i}', games=2, parallel=2, pairs=[[{}, {}], [{}, {}]])
            for i in range(3)])))
        self.seen = []
        self.spec = dict(SPEC, profile=native.TEXT_PROFILE + '-pass')

    def args(self, name, *options):
        return native.arguments([str(self.workload), str(self.folder / name),
                                 '--iterations', '3', '--epochs', '2', '--length', '3',
                                 '--width', '16', '--depth', '2', '--batch', '6', '--resident',
                                 '--audit-workers', '2', '--forced-passes', '--captions',
                                 *map(str, options)])

    def play(self, settings, jobs, networks, *, simulator, **kwargs):
        # Draw from the global Torch stream too. This makes a reseed on
        # recovery observable even though the ordinary actor is stateless
        # between games and takes its own per-seat draws.
        self.assertEqual(networks['net']._index_mode, 'dense')
        self.seen.append((settings['seed'], torch.rand(3).tolist()))
        paths = []
        results = []
        for j in range(len(jobs)):
            results.append(dict(i=j, winner='corp', steps=10))
            for side in (0, 1):
                seq = seat(side, labels=False)
                row = seq.rows[0]
                row[9] += 2*j
                seq.rows[-1][3] = seq.result
                paths.append([(r, *h) for r, h in zip(seq.rows, seq.behavior, strict=True)])
        simulator.trace = [[0]*10 for _ in jobs]
        simulator.digests = ['a'*64]*len(jobs)
        return results, paths

    def simulate(self, args, *, complete=True):
        evidence = [dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64)
                    for i in range(2 if complete else 1)]
        with patch.object(native, 'manual_schema', return_value=self.spec), \
                patch.object(native, 'play', side_effect=self.play), \
                patch.object(native, 'audit_games', return_value=evidence), redirect_stdout(io.StringIO()):
            native.run(args)

    def assert_identical(self, left, right):
        if isinstance(left, dict):
            self.assertEqual(left.keys(), right.keys())
            for key, value in left.items():
                self.assert_identical(value, right[key])
        elif isinstance(left, torch.Tensor):
            torch.testing.assert_close(left, right, rtol=0, atol=0)
        else:
            self.assertEqual(left, right)

    def test_portable_checkpoint_replays_remaining_updates_after_parent_removal(self):
        parent = self.folder / 'initial.pt'
        args = self.args('full', '--resumable', '--action-attention-lr', '.0002',
                         '--mechanics-weight', '0', '--transfer', '--checkpoint', parent)
        model = native.Policy(SPEC, width=16, depth=2, mechanics=True)
        native.save(parent, model, native.native_optimizer(model, .001), 1, teacher_free=False)
        initial_hash = digest(parent)
        self.simulate(args)
        parent.unlink()
        checkpoint = args.output / '0000.pt'
        copy = self.folder / 'restored.pt'
        copy.write_bytes(checkpoint.read_bytes())
        restart = self.args('new', '--resume', copy, '--resume-sha256', digest(checkpoint),
                            '--action-attention-lr', '.0002', '--mechanics-weight', '0', '--audit-workers', '1')
        self.simulate(restart)
        self.assertEqual(self.seen[3:], self.seen[1:3])
        self.assertFalse((restart.output / '0000.pt').exists())
        self.assertEqual(json.loads((restart.output / 'args.json').read_bytes())['start_iteration'], 1)
        for name in ('0001.pt', '0002.pt'):
            full, resumed = [torch.load(folder / name, map_location='cpu', weights_only=True)
                             for folder in (args.output, restart.output)]
            self.assert_identical(resumed, full)
        self.assertEqual(resumed['step'], 6)
        metadata = resumed['metadata']
        self.assertFalse(metadata['teacher_free'])
        self.assertEqual(metadata['games'], 6)
        self.assertEqual(metadata['resume']['initial_sha256'], initial_hash)
        self.assertEqual(metadata['resume']['next_iteration'], 3)
        self.assertEqual(metadata['resume']['workload_sha256'], digest(self.workload))
        self.assertFalse(list(restart.output.glob('*.partial')))

    def test_catalogue_embedding_is_update_only_and_locked_on_resume(self):
        self.check_catalogue('embedding')

    def test_catalogue_padding_is_update_only_and_locked_on_resume(self):
        self.check_catalogue('padding')

    def check_catalogue(self, mode):
        flag = '--catalogue-' + mode
        key = 'catalogue_' + mode
        dense = self.args('dense', '--resumable')
        self.simulate(dense)
        full = self.args(mode, '--resumable', flag)
        real_epoch = native.epoch
        updates = []

        def update(model, *args, **kwargs):
            self.assertEqual(model._index_mode, mode)
            updates.append(model)
            return real_epoch(model, *args, **kwargs)

        def restart(args, *options):
            first = args.output / '0000.pt'
            return self.args('restart', '--resume', first, '--resume-sha256', digest(first), *options)

        with patch.object(native, 'epoch', side_effect=update):
            self.simulate(full)
            resumed = restart(full, flag)
            self.simulate(resumed)
        self.assertEqual(len(updates), 10)
        self.assertTrue(all(model._index_mode == 'dense' for model in updates))
        ordinary, changed, continued = [
            torch.load(args.output / '0002.pt', map_location='cpu', weights_only=True)
            for args in (dense, full, resumed)]
        self.assert_identical(changed, continued)
        # This tiny CPU fixture is exact. GPU accumulation order may differ.
        for field in ('config', 'model', 'optimizer'):
            self.assert_identical(ordinary[field], changed[field])
        for args, state in ((dense, ordinary), (full, changed)):
            meta = state['metadata']
            for config in (json.loads((args.output / 'args.json').read_bytes()), meta, meta['resume']['config']):
                if args is dense:
                    self.assertNotIn(key, config)
                else:
                    self.assertIs(config[key], True)
        for mixed in (restart(dense, flag), restart(full)):
            with self.assertRaisesRegex(ValueError, 'recipe'):
                self.simulate(mixed)
        self.assertEqual(len(self.seen), 8)

    def test_verification_precedes_deserialization_and_output(self):
        invalid = self.folder / 'wrong.pt'
        invalid.write_bytes(b'not a checkpoint')
        args = self.args('out', '--resume', invalid, '--resume-sha256', 'a'*64)
        with patch.object(torch, 'load', side_effect=AssertionError('untrusted bytes')), \
                self.assertRaisesRegex(ValueError, 'SHA256'):
            self.simulate(args)
        self.assertFalse(args.output.exists())
        self.assertFalse(self.seen)

    def test_schedule_settings_audit_and_optimizer_fail_closed(self):
        self.simulate(self.args('full', '--resumable'))
        self.seen.clear()
        first = self.folder / 'full/0000.pt'

        def reject(checkpoint, message, *options):
            trial = self.args('new', '--resume', checkpoint, '--resume-sha256', digest(checkpoint), *options)
            with self.assertRaisesRegex(ValueError, message):
                self.simulate(trial)
            self.assertFalse(trial.output.exists())
            self.assertFalse(self.seen)

        reject(self.folder / 'full/0002.pt', 'complete')
        reject(first, 'recipe', '--seed', '41')
        reject(first, 'recipe', '--epochs', '1')
        reject(first, 'recipe', '--lr', '.003')
        for field, message in [('missing', 'supported'), ('audit', 'audit'), ('parameter_names', 'order'),
                               ('moments', 'optimizer'), ('ancestry', 'ancestry')]:
            state = torch.load(first, weights_only=True, map_location='cpu')
            boundary = state['metadata']['resume']
            if field == 'missing':
                del state['metadata']['resume']
            elif field == 'audit':
                boundary['audit']['checked'].pop()
            elif field == 'parameter_names':
                boundary['parameter_names'][0].reverse()
            elif field == 'moments':
                state['optimizer']['state'].popitem()
            else:
                state['metadata']['teacher_free'] = False
            corrupt = self.folder / 'corrupt.pt'
            torch.save(state, corrupt)
            reject(corrupt, message)
        self.workload.write_bytes(self.workload.read_bytes().replace(b'episode/2', b'different/2'))
        reject(first, 'workload')

    def test_audit_must_finish_and_legacy_output_stays_unchanged(self):
        with self.assertRaisesRegex(ValueError, 'audit'):
            self.simulate(self.args('partial', '--resumable'), complete=False)
        self.assertFalse(list((self.folder / 'partial').glob('*.pt')))
        self.simulate(self.args('old'))
        args = json.loads((self.folder / 'old/args.json').read_bytes())
        self.assertFalse(set(args) & {'resume', 'resumable', 'resume_sha256', 'start_iteration'})
        saved = torch.load(self.folder / 'old/0000.pt', weights_only=True, map_location='cpu')
        self.assertNotIn('resume', saved['metadata'])

    def test_reject_ambiguous_modes_and_missing_pin(self):
        for options in [('--catalogue-embedding', '--epochs', '0'),
                        ('--catalogue-padding', '--epochs', '0'),
                        ('--catalogue-padding', '--catalogue-embedding'),
                        ('--resumable', '--epochs', '0'), ('--resumable', '--audit-workers', '0'),
                        ('--resume', 'bad'), ('--resume-sha256', 'a'*64),
                        ('--resume', 'a', '--resume-sha256', 'b'*64, '--checkpoint', 'c')]:
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                self.args('invalid', *options)
