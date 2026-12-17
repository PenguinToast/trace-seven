"""CPU checks for post-game labels and the isolated flatline predictor."""
from copy import deepcopy
from pathlib import Path
import random
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hazard
import train
from arena import Trajectory
from learning import epoch
from model import batch_rows, load, save
from test_belief_loss import learner, seat, SPEC


def label(seq, reason='flatline', *, pilot='net', practice=False, winner='corp'):
    hazard.label([(0, seq)], [dict(runner=pilot, practice=practice)], [dict(winner=winner, reason=reason)])
    return seq


def update(net, opt, head, practice=False):
    sequences = [seat(0), label(seat(1), practice=practice), label(seat(1), 'points', practice=practice)]
    args = SimpleNamespace(length=3, batch=9, entropy=.003, kl_penalty=.2, beliefs=True)
    return epoch(net, opt, sequences, args, random.Random(2), rl=True, hazard=head)


class HazardTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def assertSameHead(self, before, after):
        self.assertEqual(before.pop('mode'), after.pop('mode'))
        torch.testing.assert_close(before, after, atol=0, rtol=0)

    def test_decision_horizon_includes_last_move_across_blocks_and_forced_prompts(self):
        seq = seat(1)
        seq.rows = seq.rows * 3 + [seq.rows[3]]  # finish on a forced prompt
        label(seq)
        expected = [0, 0, 0, -1, 0] + [1, 1, 1, -1, 1]*2 + [-1]
        self.assertEqual(seq.hazard.tolist(), expected)
        batch = hazard.batch_labels([(seq, 7), (seq, 13), (seat(0), 0)], 5)
        self.assertEqual(batch.tolist(), expected[7:12] + expected[13:] + [-1]*7)
        for kwargs in [dict(reason='points'), dict(winner='runner', reason='exhaustion')]:
            s = seat(1)
            s.result = 1 if kwargs.get('winner') else -1
            self.assertEqual(label(s, **kwargs).hazard.tolist(), [0, 0, 0, -1, 0])
        for kwargs in [dict(practice=True), dict(pilot='past'), dict(winner=None), dict(reason=None)]:
            self.assertIsNone(label(seq, **kwargs).hazard)
        self.assertIsNone(label(seat(0)).hazard)
        with self.assertRaisesRegex(ValueError, 'Misaligned'):
            label(seat(1), winner='runner')

    def test_shared_only_affects_play_via_training_and_metrics_exclude_masked_rows(self):
        policy, optimizer = learner()
        choices = [seat(1).rows[0]]*2
        x = batch_rows(choices, 'cpu', policy.spec)
        hidden = torch.zeros(2, policy.width)
        inference = policy(*x, hidden)
        self.assertEqual(len(inference), 4)
        extra = policy(*x, hidden, selected=torch.tensor([0, 1]), return_chosen=True)
        for original, trained in zip(inference, extra[:4], strict=True):
            torch.testing.assert_close(original, trained, atol=0, rtol=0)
        self.assertFalse(torch.equal(extra[-1][0], extra[-1][1]))
        shared = hazard.Hazard(policy, 'shared')
        other, opt = learner()
        update(other, opt, None)
        report = update(policy, optimizer, shared)['hazard']
        self.assertEqual((report['choices'], report['positives'], report['prevalence']), (8, 4, .5))
        self.assertFalse(torch.equal(policy.readout.out.weight, other.readout.out.weight))
        with torch.no_grad():
            shared.head[-1].weight.zero_()
            shared.head[-1].bias.zero_()
            shared.totals.zero_()
            shared.loss(torch.ones(4, 16), np.array([-1, 1, -1, 0], np.float32))
            self.assertEqual(shared.report()['brier'], .25)

    def test_detached_is_bit_identical_and_masked_batches_preserve_head_moments(self):
        plain, original = learner()
        probe, optimizer = learner()
        rng = torch.get_rng_state()
        head = hazard.Hazard(probe, 'detached')
        self.assertTrue(torch.equal(torch.get_rng_state(), rng))
        for _ in range(2):
            bare = update(plain, original, None)
            measured = update(probe, optimizer, head)
            measured.pop('hazard')
            self.assertEqual(measured, bare)
            torch.testing.assert_close(plain.state_dict(), probe.state_dict(), rtol=0, atol=0)
            torch.testing.assert_close(original.state_dict(), optimizer.state_dict(), rtol=0, atol=0)
        self.assertTrue(head.optimizer.state)
        prior = deepcopy(head.snapshot())
        metrics = update(probe, optimizer, head, practice=True)
        self.assertEqual(metrics['hazard']['choices'], 0)
        self.assertIsNone(metrics['hazard']['brier'])
        self.assertSameHead(prior, head.snapshot())

    def test_serialized_head_and_adam_resume_without_changing_player_schema(self):
        net, opt = learner()
        head = hazard.Hazard(net, 'shared')
        update(net, opt, head)
        with TemporaryDirectory() as directory:
            path = Path(directory) / 'checkpoint.pt'
            save(path, net, opt, 100, teacher_free=True)
            _, plain = load(path, SPEC, 'cpu')
            self.assertNotIn('hazard', plain)
            save(path, net, opt, 100, hazard=head, teacher_free=True, hazard_mode='shared')
            restored, checkpoint = load(path, SPEC, 'cpu')
            self.assertEqual(checkpoint['config'], plain['config'])
            torch.testing.assert_close(checkpoint['model'], plain['model'], atol=0, rtol=0)
            torch.testing.assert_close(checkpoint['optimizer'], plain['optimizer'], atol=0, rtol=0)
            self.assertFalse(any(k.startswith('hazard') for k in restored.state_dict()))
            resumed = hazard.configure(restored, 'shared', 'self', checkpoint, False)
            reset = hazard.configure(restored, 'shared', 'self', checkpoint, True)
            self.assertFalse(reset.optimizer.state)
            self.assertSameHead(head.snapshot(), resumed.snapshot())
            trunk = [v for k, v in restored.named_parameters() if not k.startswith('belief.')]
            other = torch.optim.AdamW([dict(params=trunk), dict(params=restored.belief.parameters())], fused=True)
            other.load_state_dict(checkpoint['optimizer'])
            update(net, opt, head)
            update(restored, other, resumed)
            self.assertSameHead(head.snapshot(), resumed.snapshot())
            torch.testing.assert_close(net.state_dict(), restored.state_dict(), atol=0, rtol=0)
            with self.assertRaisesRegex(ValueError, 'Incompatible'):
                hazard.configure(restored, 'detached', 'self', checkpoint, False)
            del checkpoint['hazard']
            with self.assertRaisesRegex(ValueError, 'Missing'):
                hazard.configure(restored, 'shared', 'self', checkpoint, False)

    def test_reject_scripted_and_cross_ancestry_opponents(self):
        model, _ = learner()
        scratch, imitation = [dict(metadata=dict(teacher_free=v)) for v in (True, False)]
        for starter, rival in ((scratch, imitation), (imitation, scratch), (None, imitation)):
            with self.assertRaisesRegex(ValueError, 'ancestry'):
                hazard.configure(model, 'shared', 'league', starter, False, rival)
        for starter in (imitation, scratch):
            self.assertIsNotNone(hazard.configure(model, 'shared', 'league', starter, False, starter))
        with self.assertRaisesRegex(ValueError, 'self-play'):
            hazard.configure(model, 'shared', 'hard', imitation, False)

    def test_trainer_uses_real_job_indices_before_labeling_and_persists_mode(self):
        # Supply only synthetic completed trajectories. No game or GPU is run.
        outputs = [dict(winner='corp', reason='points', points=[7, 5]),
                   dict(winner='corp', reason='flatline', points=[3, 2])]
        runner = seat(1)
        runner.rows[-1][3] = -1
        trajectory = Trajectory(1)
        trajectory.extend((r, *old) for r, old in zip(runner.rows, runner.behavior))
        with TemporaryDirectory() as directory, patch.object(train, 'schema', return_value=SPEC), \
                patch.object(train, 'play', return_value=(outputs, [trajectory])), \
                patch.object(train, 'report') as report, patch.object(torch.cuda, 'is_available', return_value=False):
            path = Path(directory) / 'scratch.pt'
            args = train.arguments(['ppo', '--output', str(path), '--games', '2', '--width', '16', '--depth', '2',
                                    '--epochs', '1', '--teacher-free', '--device', 'cpu', '--hazard', 'detached'])
            train.main(args)
            _, checkpoint = load(path, SPEC, 'cpu')
            self.assertTrue(checkpoint['metadata']['teacher_free'])
            self.assertEqual(checkpoint['hazard']['mode'], 'detached')
            ppo = next(call.kwargs['ppo'] for call in report.call_args_list if 'ppo' in call.kwargs)
            self.assertEqual(ppo['hazard']['positives'], 4)


if __name__ == '__main__':
    unittest.main()
