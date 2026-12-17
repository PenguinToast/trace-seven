"""The reference provides only seat-visible soft targets for compact self-play."""
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

from arena import pilot_profiles
from distill import _unchanged, admit, compact_student, divergences, epoch, examples, panel, targets, validation_deals
from distill_trial import validate_student
from input_probe import parts
from model import checkpoint_profile, save
from native import initialize, manual_schema
from panel import digest
from profile_trial import transfer
from test_belief_loss import learner, seat


def sample():
    pairs = []
    for row in seat(1, labels=False).rows:
        row[2] = -1
        pairs.append((row, row.copy()))
    return pairs


def write(path, data):
    path.write_text(json.dumps(data, default=str), encoding='utf8')


def initial(folder, lane='scratch'):
    """A small real profile_trial transfer, with two archived rounds."""
    scratch = lane == 'scratch'
    trace = folder / lane
    trace.mkdir()
    full, copy = folder / ('full-' + lane + '.pt'), folder / (lane + '.pt')
    net, opt = learner()
    save(full, net, opt, 111, teacher_free=scratch, games=4096)
    profile = 'manual-compact-5-pass'
    transfer(full, copy, net.spec, profile, scratch)
    workload = folder / 'workload.json'
    rounds = [dict(seed=f'trial/{i}/0', games=3, parallel=3, pairs=[[{}, {}]]*3) for i in range(2)]
    write(workload, dict(rounds=rounds))
    trial = dict(directory=folder, seed='trial', iterations=2, workers=2, slots=2)
    trial[lane] = full
    write(folder / 'experiment.json', dict(arguments=trial, frozen={lane: digest(full)},
                                           workload=digest(workload), arm='v5-pass'))
    write(trace / 'args.json', dict(output=trace, transfer=False, checkpoint=copy, checkpoint_sha256=digest(copy),
                                    workload=workload, workload_sha256=digest(workload), profile=profile,
                                    stream_audit=True, repair_mismatches=True, reference=False, audit_workers=2,
                                    captions=True, iterations=2, parallel=2, forced_passes=True))
    write(trace / '0000.json', dict(rounds[0], parallel=2, forced_passes=True, live_ice=True, subroutines=True,
                                    captions=True, mode='policy', warmup=0))
    write(trace / '0000.choices.json', [[0, 1], [0, 0], [1, 1]])
    report = dict(streamed=True, replayed=[2], disputed=[2], native_s=1., recovery_s=1., audit_s=1.)
    rows = [dict(deal=i, steps=3, passes=1, winner='corp', digest=str(i)*64) for i in range(3)]
    write(trace / '0000.audit.json', dict(report, checked=rows))
    update = dict(iteration=0, teacher_free=scratch, games=3, forced_passes=3, corp_wins=3)
    trace.with_suffix('.log').write_text(json.dumps(dict(report, verified=3)) + '\n' + json.dumps(update), encoding='utf8')
    return SimpleNamespace(trace=trace, checkpoint=full, games=2, audited_initial=True, runtime='node'), net.spec, rows


class DistillTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_initial_copy_is_opt_in_and_reaudits_even_the_unused_deals(self):
        for lane in ('scratch', 'imitation'):
            with self.subTest(lane=lane), TemporaryDirectory() as folder:
                args, spec, rows = initial(Path(folder), lane)
                with patch('distill.schema', return_value=spec), patch('distill.audit_games', return_value=rows) as replay:
                    args.audited_initial = False
                    with self.assertRaisesRegex(ValueError, 'same full policy'):
                        admit(args)
                    args.audited_initial = True
                    teacher, meta = admit(args)
                    self.assertNotIn('profile', teacher.spec)
                    self.assertEqual((meta['lane'], meta['teacher_free']), (lane, lane == 'scratch'))
                    self.assertEqual(meta['audited_initial']['parent_games'], 4096)
                    self.assertEqual(meta['audited_initial']['games'], 3)
                    self.assertEqual(replay.call_count, 1)
                    self.assertEqual(replay.call_args.args[4], [[0, 1], [0, 0], [1, 1]])
                    self.assertEqual(replay.call_args.args[5], [r['digest'] for r in rows])
                    self.assertEqual(replay.call_args.kwargs, {})
                    # Existing explicit transfers still use their original path.
                    write(args.trace / 'args.json', dict(transfer=True, checkpoint=args.checkpoint,
                                                        checkpoint_sha256=digest(args.checkpoint)))
                    with self.assertRaisesRegex(ValueError, 'inputs changed'):
                        _unchanged(args, meta)
                    args.audited_initial = False
                    self.assertNotIn('audited_initial', admit(args)[1])
                    self.assertEqual(replay.call_count, 1)

    def test_logged_digest_does_not_excuse_a_modified_compact_copy(self):
        with TemporaryDirectory() as folder:
            args, spec, rows = initial(Path(folder))
            path = args.trace.with_suffix('.pt')
            original = torch.load(path, map_location='cpu', weights_only=True)
            record = args.trace / 'args.json'
            for change in ('parent', 'ancestry', 'config', 'weights', 'dtype', 'step'):
                with self.subTest(change=change):
                    ck = deepcopy(original)
                    if change == 'parent':
                        ck['metadata']['transfer_from'] = 'a'*64
                    elif change == 'ancestry':
                        ck['metadata']['teacher_free'] = False
                    elif change == 'config':
                        ck['config']['kind_balance'] = 1.
                    elif change == 'step':
                        ck['step'] += 1
                    else:
                        name = next(iter(ck['model']))
                        v = ck['model'][name]
                        ck['model'][name] = v.double() if change == 'dtype' else v + 1
                    torch.save(ck, path)
                    write(record, dict(json.loads(record.read_bytes()), checkpoint_sha256=digest(path)))
                    with patch('distill.schema', return_value=spec), patch('distill.audit_games', return_value=rows) as audit:
                        with self.assertRaises(ValueError):
                            admit(args)
                        audit.assert_not_called()

    def test_mixed_pilots_later_rounds_and_partial_audits_are_rejected(self):
        with TemporaryDirectory() as folder:
            args, spec, rows = initial(Path(folder))
            def bad(relative, edit):
                path = args.trace / relative
                old = path.read_bytes()
                data = json.loads(old)
                edit(data)
                write(path, data)
                try:
                    with self.assertRaises(ValueError):
                        admit(args)
                finally:
                    path.write_bytes(old)
            with patch('distill.schema', return_value=spec), patch('distill.audit_games', return_value=rows) as audit:
                bad('args.json', lambda d: d.update(opponent='past'))
                bad('args.json', lambda d: d.update(checkpoint=args.trace / '0000.pt'))
                bad('args.json', lambda d: d.update(output=Path(folder) / 'imitation'))
                bad('../experiment.json', lambda d: d['frozen'].update(scratch='1'*64))
                bad('../experiment.json', lambda d: d['arguments'].update(run_history=True))
                bad('0000.json', lambda d: d.update(seed='trial/1/0'))
                bad('0000.json', lambda d: d['pairs'][1][1].update(name='other'))
                bad('0000.json', lambda d: d.update(ordinals=[0, 1, 2]))
                bad('0000.choices.json', lambda d: d[2].pop())
                bad('0000.audit.json', lambda d: d['checked'].pop())
                bad('0000.audit.json', lambda d: d['checked'][2].update(winner=None))
                bad('0000.audit.json', lambda d: d.update(replayed=[]))
                audit.assert_not_called()
                bad('0000.audit.json', lambda d: d['checked'][2].update(digest='f'*64))
                audit.assert_called_once()

    def test_final_repaired_choices_have_to_pass_the_independent_referee(self):
        with TemporaryDirectory() as folder:
            args, spec, rows = initial(Path(folder), 'imitation')
            # Keep every count and winner intact, but change a chosen index
            # on the recovered third deal outside the requested two.
            write(args.trace / '0000.choices.json', [[0, 1], [0, 0], [1, 0]])

            def referee(command, input, **kwargs):
                self.assertEqual(command[-1], args.trace / '0000.json')
                replies = []
                for line in input.splitlines():
                    request = json.loads(line)
                    self.assertTrue(request['complete'])
                    row = rows[request['deal']]
                    if request['deal'] == 2:
                        self.assertEqual(request['choices'], [1, 0])
                        row = dict(row, digest='f'*64)
                    replies.append(json.dumps(row))
                return SimpleNamespace(stdout='\n'.join(replies).encode())

            with patch('distill.schema', return_value=spec), patch('native_audit.subprocess.run', side_effect=referee):
                with self.assertRaisesRegex(ValueError, 'TS disagreement on deal 2'):
                    admit(args)

    def test_student_checkpoint_matches_native_without_reinterpreting_history(self):
        teacher, _ = learner()
        teacher.eval().requires_grad_(False)
        with TemporaryDirectory() as folder, patch('native.schema', return_value=teacher.spec):
            args = SimpleNamespace(checkpoint=Path(folder) / 'student.pt', transfer=False)
            for version in range(2, 8):
                live, subs, text = version >= 3, version >= 4, version >= 5
                for skip in (False, True):
                    student = compact_student(teacher, skip, live, subs, text, version >= 6, version >= 7)
                    self.assertNotIn('profile', teacher.spec)
                    spec = manual_schema('node', skip, live, subs, text, version >= 6, version >= 7)
                    self.assertEqual(student.spec, spec)
                    save(args.checkpoint, student, torch.optim.AdamW(student.parameters()), 0, teacher_free=True)
                    self.assertEqual(checkpoint_profile(args.checkpoint), spec['profile'])
                    loaded, _ = initialize(args, spec, 'cpu')
                    with self.assertRaises(ValueError):
                        initialize(args, manual_schema('node', not skip, live, subs, text, version >= 6, version >= 7), 'cpu')
                    with self.assertRaises(ValueError):
                        compact_student(loaded, skip, not live)
        teacher.enable_routes()
        with self.assertRaises(ValueError):
            compact_student(teacher, False, True)

    def test_both_seats_receive_matching_compact_inputs_for_transfer_and_distilled_panels(self):
        teacher, _ = learner()
        with TemporaryDirectory() as folder, patch('distill.play', return_value=([], [])) as play:
            args = SimpleNamespace(output=Path(folder), deals=4, runtime='node', prefix='test', forced_passes=True)
            for version in range(2, 8):
                args.run_history, args.corp_text = version == 6, version == 7
                args.live_ice, args.subroutines, args.captions = version == 3, version == 4, version == 5
                student = compact_student(teacher, True, args.live_ice, args.subroutines, args.captions, args.run_history, args.corp_text)
                expected = dict(compact=True, forcedPasses=True)
                if version >= 3:
                    expected['liveIce'] = True
                if version >= 4:
                    expected['subroutines'] = True
                if version >= 5:
                    expected['captions'] = True
                if version >= 6:
                    expected['runHistory'] = True
                if version >= 7:
                    expected['corpText'] = True
                for net in (teacher, student):
                    panel(net, args, 'test')
                    config, jobs, pilots = play.call_args.args
                    self.assertIs(pilots['net'], net)
                    self.assertEqual({j['corp'] == 'net' for j in jobs}, {True, False})
                    self.assertEqual((config['manual'], config['selective']), (True, False))
                    self.assertEqual(config['timingProbe'], expected)
                    self.assertEqual(pilot_profiles(config, jobs, pilots),
                                     {} if net is teacher else {'net': student.spec['profile']})

    def test_matched_trial_rejects_crossed_parents_and_incomplete_students(self):
        with TemporaryDirectory() as folder:
            path = Path(folder)
            net, opt = learner()
            base = net.spec
            profile = 'manual-compact-5-pass'
            net.spec = dict(base, profile=profile)
            args = dict(games=6, validation=2, spread_validation=False, forced_passes=True,
                        audited_initial=True, lr=1.e-5, epochs=2)
            meta = dict(profile=profile, arguments=args, source='a'*64, lane='scratch',
                        teacher_free=True, audited_initial=dict(games=6, source_profile=profile, parent_games=20),
                        inputs={'0000.json': '0'*64, '../experiment.json': '1'*64, '../workload.json': '2'*64},
                        torch='test', simulator='3'*64, validation_deals=[4,5])
            write(path / 'study.json', meta)
            save(path / 'student.pt', net, opt, 2, **meta)
            original = validate_student(path, base, 'scratch', 'a'*64)
            self.assertEqual(original[0], 'v5-pass')
            with self.assertRaisesRegex(ValueError, 'simulator changed'):
                _unchanged(None, meta)
            for changed in [dict(meta, simulator='4'*64),
                            dict(meta, inputs={**meta['inputs'], '0000.json': '5'*64}),
                            dict(meta, audited_initial=dict(meta['audited_initial'], source_profile='manual-compact-6-pass'))]:
                write(path / 'study.json', changed)
                save(path / 'student.pt', net, opt, 2, **changed)
                self.assertNotEqual(original, validate_student(path, base, 'scratch', 'a'*64))
            write(path / 'study.json', meta)
            for lane, source in [('scratch', 'b'*64), ('imitation', 'a'*64)]:
                with self.assertRaisesRegex(ValueError, 'audited transfer'):
                    validate_student(path, base, lane, source)
            save(path / 'student.pt', net, opt, 1, **meta)
            with self.assertRaisesRegex(ValueError, 'training record'):
                validate_student(path, base, 'scratch', 'a'*64)

    def test_validation_is_reserved_per_game_across_the_whole_registration_schedule(self):
        indices = validation_deals(432, 72, True)
        self.assertEqual(indices, validation_deals(432, 72, True))
        self.assertEqual([i // 6 for i in indices], list(range(72)))
        self.assertEqual(validation_deals(64, 16, False), list(range(48, 64)))
        args = SimpleNamespace(games=3, forced_passes=False)
        rows = []
        for i in range(args.games):
            for side in (1, 0):
                full, small = sample()[0]
                full[4] = small[4] = side
                small[5] = i
                rows.append(((i, side), full, small))
        teacher, _ = learner()
        with patch('distill.paired_rows', return_value=rows):
            train, valid = examples(args, teacher.eval(), {1})
            def seats(group):
                return [(int(h[0][0][0][5]), int(h[0][0][0][4])) for h in group]
            self.assertEqual(seats(train), [(0, 0), (0, 1), (2, 0), (2, 1)])
            self.assertEqual(seats(valid), [(1, 0), (1, 1)])
            rows.pop()
            with self.assertRaisesRegex(ValueError, 'Missing seat'):
                examples(args, teacher, {1})

    def test_detached_targets_include_forced_steps_and_reset_each_seat(self):
        teacher, _ = learner()
        teacher.eval()
        pairs = sample()
        separate = targets(teacher, pairs, 1)
        together = targets(teacher, pairs)
        self.assertFalse(together[0][1].requires_grad)
        self.assertEqual(len(separate), 5)
        for i, (rows, logits, values) in enumerate(separate):
            torch.testing.assert_close(logits[0], together[0][1][i, :rows[0][1]])
            torch.testing.assert_close(values[0], together[0][2][i])
        score = epoch(deepcopy(teacher), [separate, together])['runner']
        self.assertEqual(score['decisions'], 8)
        self.assertEqual(score['changed'], 0.)
        self.assertAlmostEqual(score['kl'], 0., places=5)

    def test_no_private_targets_menu_swaps_or_cross_seat_history(self):
        teacher, _ = learner()
        pairs = sample()
        for col, value in ((2, 0), (3, 1), (-1, 1), (4, 0)):
            bad = deepcopy(pairs)
            bad[1][0][col] = value
            with self.assertRaises(ValueError):
                targets(teacher, bad)
        parts(pairs[2][1])[2][:, 1] = [2, 1]
        with self.assertRaises(ValueError):
            targets(teacher, pairs)

    def test_bypassed_pass_updates_only_reference_and_retains_alignment(self):
        teacher, _ = learner()
        teacher.eval()
        pairs = sample()
        for full, small in (pairs[0],pairs[3]):
            for row in (full,small):
                parts(row)[2][0,1] = 12
        normal = targets(teacher, pairs, 1)
        bypass = targets(teacher, pairs, 1, forced_passes=True)
        self.assertEqual(len(bypass), 4)
        for (rows, logits, value), j in zip(bypass, [0,1,2,4], strict=True):
            self.assertIs(rows[0], pairs[j][1])
            torch.testing.assert_close(logits, normal[j][1])
            torch.testing.assert_close(value, normal[j][2])
        # Keep the conditional probability at step 5 even though pass 4
        # is absent from the compact model's recurrent history.
        self.assertEqual(epoch(teacher, [bypass])['runner']['decisions'], 4)

    def test_padding_is_outside_the_distribution_and_training_changes_only_student(self):
        logits = torch.tensor([[.1, -.2], [.3, -torch.inf]], requires_grad=True)
        reference = torch.tensor([[.4, .8], [1., -torch.inf]])
        loss, choices = divergences(logits, reference, .6)
        self.assertEqual(choices.tolist(), [True, False])
        self.assertEqual(float(loss[1].detach()), 0.)
        loss.sum().backward()
        self.assertTrue(torch.isfinite(logits.grad).all())
        self.assertEqual(logits.grad[1].abs().sum(), 0.)
        teacher, _ = learner()
        teacher.eval()
        student, opt = learner()
        pairs = sample()
        parts(pairs[2][1])[2][0, 22] = -23
        fixed = deepcopy(teacher.state_dict())
        data = [targets(teacher, pairs, 2)]
        epoch(student, data, opt)
        self.assertTrue(any(not torch.equal(v, fixed[k]) for k, v in student.state_dict().items()))
        self.assertTrue(all(torch.equal(v, fixed[k]) for k, v in teacher.state_dict().items()))
        self.assertTrue(all(p.grad is None for p in teacher.parameters()))
