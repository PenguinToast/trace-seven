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

import numpy as np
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
                extra = networks['net'].state_width - networks['net'].width
                if extra:
                    seq.behavior = [(logp, value, np.pad(hidden, (0, extra)))
                                    for logp, value, hidden in seq.behavior]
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

    def test_aligned_temperature_is_training_only_and_resumes_exactly(self):
        from learning import _host_batch
        args = self.args('aligned', '--align-temperature', '--resumable')
        self.simulate(args)
        checkpoint = args.output / '0000.pt'
        resume = ('--resume', checkpoint, '--resume-sha256', digest(checkpoint))
        with self.assertRaisesRegex(ValueError, 'recipe'):
            self.simulate(self.args('ordinary', *resume))
        restart = self.args('restart', *resume, '--align-temperature')
        self.simulate(restart)
        net, full = native.load(args.output/'0002.pt', self.spec, 'cpu')
        self.assert_identical(native.load(restart.output/'0002.pt', self.spec, 'cpu')[1], full)
        self.assertTrue(full['metadata']['align_temperature'])
        batch, hidden, _, selected, *_ = _host_batch(net, [(seat(0), 0), (seat(1), 0)], 5, True, False)
        raw = net(*batch, hidden=hidden, selected=selected)
        expected = (raw[0] / .6).log_softmax(1).gather(1, selected[:, None]).sum()
        expected_grad, = torch.autograd.grad(expected, net.policy[-1].weight)
        native._align_temperature(net)
        aligned = net(*batch, hidden=hidden, selected=selected)
        torch.testing.assert_close(aligned[1:], raw[1:], rtol=0, atol=0)
        torch.testing.assert_close(aligned[0], raw[0] / .6, rtol=0, atol=0)
        logp = aligned[0].log_softmax(1).gather(1, selected[:, None]).sum()
        grad, = torch.autograd.grad(logp, net.policy[-1].weight)
        self.assertGreater(float(grad.norm()), 0.)
        torch.testing.assert_close(grad, expected_grad, rtol=0, atol=0)

    def test_seat_projection_restart_requires_both_heads_and_the_same_recipe(self):
        full = self.args('full', '--seat-projection', '--resumable')
        self.simulate(full)
        checkpoint = full.output / '0000.pt'
        resume = ('--resume', checkpoint, '--resume-sha256', digest(checkpoint))
        with self.assertRaisesRegex(ValueError, 'recipe'):
            self.simulate(self.args('missing', *resume))
        restart = self.args('restart', *resume, '--seat-projection')
        self.simulate(restart)
        actual, expected = [native.load(a.output / '0002.pt', self.spec, 'cpu')[1]
                            for a in (restart, full)]
        self.assert_identical(actual, expected)
        self.assertTrue(actual['metadata']['seat_projection'])
        self.assertFalse(torch.equal(actual['model']['policy.1.weight'], actual['model']['runner_projection.weight']))

    def test_recent_added_to_split_parent_preserves_projection_and_optimizer_order(self):
        parent = self.folder / 'split.pt'
        model = native.Policy(self.spec, width=16, depth=2, mechanics=True, seat_projection=True)
        with torch.no_grad():
            model.runner_projection.bias.add_(.125)
        native.save(parent, model, native.native_optimizer(model, .001), 1,
                    teacher_free=True, profile=self.spec['profile'], seat_projection=True)
        flags = ('--recent-seed', 19, '--seat-projection')
        full = self.args('full', '--resumable', '--checkpoint', parent, *flags)
        child, _ = native.initialize(full, self.spec, 'cpu')
        self.assert_identical(model.runner_projection.state_dict(), child.runner_projection.state_dict())
        self.simulate(full)
        first = full.output / '0000.pt'
        restart = self.args('restart', '--resume', first, '--resume-sha256', digest(first), *flags)
        self.simulate(restart)
        self.assert_identical(*(native.load(a.output / '0002.pt', self.spec, 'cpu')[1]
                                for a in (full, restart)))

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

    def test_structured_transfer_and_resume_are_bound_to_the_exact_history_profile(self):
        self.check_link_variant('structured_runs', 'linked_choices', 10)

    def test_choice_transfer_and_resume_are_bound_to_the_exact_menu_profile(self):
        self.check_link_variant('linked_choices', 'structured_runs', 11)

    def check_link_variant(self, feature, other, version):
        from model import checkpoint_profile
        flag = '--'+feature.replace('_', '-')
        parent = self.folder / 'parent.pt'
        model = native.Policy(SPEC, width=16, depth=2, mechanics=True)
        native.save(parent, model, native.native_optimizer(model, .001), 1, teacher_free=True)
        args = self.args(f'v{version}', flag, '--transfer', '--checkpoint', parent, '--resumable')
        with patch.object(native, 'schema', return_value=SPEC):
            self.spec = native.manual_schema('bun', True, True, True, True, True,
                                             access_links=True, current_links=True, **{feature: True})
        self.simulate(args)
        checkpoint = args.output / '0000.pt'
        self.assertEqual(checkpoint_profile(checkpoint), f'manual-compact-{version}-pass')
        workload = json.loads((args.output/'0000.json').read_bytes())
        self.assertNotIn(other, workload)
        self.assertNotIn(other, json.loads((args.output/'args.json').read_bytes()))
        self.assertTrue(all(workload[k] is True for k in (feature, 'current_links', 'access_links',
                                                        'forced_passes', 'captions', 'run_history')))
        restart = ['--resume', checkpoint, '--resume-sha256', digest(checkpoint)]
        restored = self.args(f'restore-v{version}', flag, *restart)
        self.simulate(restored)
        end = [torch.load(f/'0002.pt', map_location='cpu', weights_only=True)
               for f in (args.output, restored.output)]
        self.assertTrue(end[0]['metadata']['teacher_free'])
        self.assert_identical(*end)
        self.spec = dict(SPEC, profile='manual-compact-9-pass')
        with self.assertRaises(ValueError):
            self.simulate(self.args('wrong', '--current-links', *restart))
        with self.assertRaises(ValueError):
            native.initialize(self.args('relabel', '--checkpoint', checkpoint, '--transfer'), self.spec, 'cpu')

    def test_frozen_board_is_excluded_from_adamw_and_stays_frozen_after_restart(self):
        self.spec = dict(SPEC, profile='manual-compact-9-pass')
        parent = self.folder / 'scratch.pt'
        model = native.Policy(self.spec, width=16, depth=2, mechanics=True)
        flags = ['--current-links', '--freeze-board']
        args = self.args('frozen', *flags, '--checkpoint', parent, '--resumable')
        for teacher_free in (False, True):
            native.save(parent, model, native.native_optimizer(model, .001), 1,
                        profile=self.spec['profile'], teacher_free=teacher_free)
            if not teacher_free:
                with self.assertRaisesRegex(ValueError, 'teacher-free'):
                    self.simulate(args)
        self.simulate(args)
        opening = args.output/'0000.pt'
        restart = ['--resume', opening, '--resume-sha256', digest(opening)]
        restored = self.args('restored', *flags, *restart)
        self.simulate(restored)
        a, b = [torch.load(out/'0002.pt', map_location='cpu', weights_only=True)
                for out in (args.output, restored.output)]
        self.assert_identical(a, b)
        self.assertTrue(a['metadata']['freeze_board'])
        trainable, = a['metadata']['resume']['parameter_names']
        frozen = {name for name, _ in model.named_parameters()} - set(trainable)
        self.assertEqual({name.split('.')[0] for name in frozen}, {
            'design', 'text', 'zone', 'piece', 'input_norm', 'send', 'receive', 'local_norm'})
        for name in frozen:
            self.assert_identical(model.state_dict()[name], a['model'][name])
        for name in ('queries', 'history.weight_ih_l0', 'policy.1.weight', 'value.0.weight'):
            self.assertFalse(torch.equal(model.state_dict()[name], a['model'][name]), name)
        with self.assertRaisesRegex(ValueError, 'recipe'):
            self.simulate(self.args('unfreeze', '--current-links', *restart))
        with self.assertRaisesRegex(ValueError, 'compact parent'):
            self.simulate(self.args('empty', *flags))

    def test_recent_scratch_only_fork_is_neutral_and_resumes_learned_memory(self):
        parent = self.folder / 'parent.pt'
        model = native.Policy(self.spec, width=16, depth=2, mechanics=True)
        base = ('--resumable', '--checkpoint', parent)
        full = self.args('recent', *base, '--recent-seed', 19)
        for teacher_free in (False, True):
            native.save(parent, model, native.native_optimizer(model, .001), 1,
                        teacher_free=teacher_free, profile=self.spec['profile'])
            if not teacher_free:
                with self.assertRaisesRegex(ValueError, 'teacher-free'):
                    self.simulate(full)
        torch.manual_seed(17)
        plain, _ = native.initialize(self.args('ordinary', *base), self.spec, 'cpu')
        after = torch.get_rng_state()
        torch.manual_seed(17)
        child, _ = native.initialize(full, self.spec, 'cpu')
        self.assertTrue(torch.equal(after, torch.get_rng_state()))
        self.assertEqual(child.state_width, plain.width + 256)
        self.assertEqual(child.relation.out.weight.count_nonzero(), 0)
        for name, value in plain.state_dict().items():
            self.assertTrue(torch.equal(value, child.state_dict()[name]))
        from native_trial import check_prefix
        control = self.args('ordinary', *base)
        for arm in (control, full):
            self.seen.clear()
            with arm.output.with_suffix('.log').open('w') as stream, \
                    patch.object(native, 'print', create=True, side_effect=lambda s, **kw: print(s, file=stream)):
                self.simulate(arm)
        check_prefix(full.output, control.output, 1, identical_updates=False, standard_credit=True)
        with self.assertRaisesRegex(ValueError, 'PPO input'):
            check_prefix(full.output, control.output, 1, identical_updates=False)
        initial = full.output / '0000.pt'
        learner, state = native.load(initial, self.spec, 'cpu')
        self.assertGreater(learner.relation.out.weight.norm(), 0.)
        self.assertEqual(state['metadata']['resume']['initial_sha256'], digest(parent))
        resume = ('--resume', initial, '--resume-sha256', digest(initial))
        with self.assertRaisesRegex(ValueError, 'recipe'):
            self.simulate(self.args('wrong', *resume, '--recent-seed', 20))
        restart = self.args('restart', *resume, '--recent-seed', 19)
        self.simulate(restart)
        self.assertEqual(self.seen[3:], self.seen[1:3])
        self.assert_identical(*(native.load(a.output / '0002.pt', self.spec, 'cpu')[1]
                                for a in (full, restart)))
        for changes in (dict(teacher_free=False), dict(recent_seed=True), dict(resume={}),
                        dict(relation_fork={}), dict(profile='wrong')):
            with self.assertRaisesRegex(ValueError, 'compact Scratch'):
                native.save(self.folder / 'bad.pt', learner, native.native_optimizer(learner, .001),
                            2, **dict(state['metadata'], **changes))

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
                        ('--recent-seed', 0), ('--recent-seed', 1, '--checkpoint', 'a'),
                        ('--recent-seed', -1, '--resumable', '--checkpoint', 'a'),
                        ('--recent-seed', 2**63, '--resumable', '--checkpoint', 'a'),
                        ('--recent-seed', 3, '--resumable', '--checkpoint', 'a', '--transfer'),
                        ('--catalogue-padding', '--epochs', '0'),
                        ('--catalogue-padding', '--catalogue-embedding'),
                        ('--resumable', '--epochs', '0'), ('--resumable', '--audit-workers', '0'),
                        ('--resume', 'bad'), ('--resume-sha256', 'a'*64),
                        ('--resume', 'a', '--resume-sha256', 'b'*64, '--checkpoint', 'c')]:
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                self.args('invalid', *options)
