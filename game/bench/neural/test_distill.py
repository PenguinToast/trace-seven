"""The reference provides only seat-visible soft targets for compact self-play."""
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

from arena import pilot_profiles
from distill import compact_student, divergences, epoch, panel, targets
from input_probe import parts
from model import checkpoint_profile, save
from native import initialize, manual_schema
from test_belief_loss import learner, seat


def sample():
    pairs = []
    for row in seat(1, labels=False).rows:
        row[2] = -1
        pairs.append((row, row.copy()))
    return pairs


class DistillTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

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
