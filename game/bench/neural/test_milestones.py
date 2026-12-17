"""CPU checks for selected-action outcomes and their isolated optimizer."""
from copy import deepcopy
import math
from pathlib import Path
import random
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import milestones
from learning import epoch
from resident import Resident
from test_belief_loss import learner, seat, SPEC


def fixtures():
    corp, runner = seat(0), seat(1)
    for seq, index, kind in [(corp, 0, 4), (corp, 4, 5), (runner, 2, 3), (runner, 4, 3)]:
        row = seq.rows[index]
        at = 52 + int(row[0])*32 + int(row[2])*36
        row[at:at+2] = [int(seq is corp), kind]
    job = dict(corp='net', runner='net')
    outcome = dict(winner='corp', reason='points',
                   milestones=dict(corp=[[0, 1, 0], [4, -1, 0]], runner=[[2, 1, 1], [4, 0, 0]]))
    return corp, runner, job, outcome


def update(net, optimizer, head, *, staged=False, practice=False):
    corp, runner, job, outcome = fixtures()
    milestones.attach([(0, corp), (0, runner)], [dict(job, practice=practice)], [outcome])
    args = SimpleNamespace(length=3, batch=6, entropy=.003, kl_penalty=.2, beliefs=True)
    resident = Resident([corp, runner], SPEC, args.length, 'cpu') if staged else None
    return epoch(net, optimizer, [corp, runner], args, random.Random(2),
                 rl=True, hazard=head, resident=resident)


class MilestoneTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_labels_use_own_prompt_indices_across_forced_choices_and_block_boundaries(self):
        corp, runner, job, outcome = fixtures()
        indexed = [(1, runner), (1, corp)]
        milestones.attach(indexed, [{}, job], [{}, outcome])
        masked = [-1]*4
        batch = milestones.batch_labels([(runner, 2), (corp, 4), (corp, 0)], 3)
        self.assertEqual(batch.tolist(), [
            [-1, -1, 1, 1], masked, [-1, -1, 0, 0],
            [-1, 0, -1, -1], masked, masked,
            [1, 0, -1, -1], masked, masked])
        self.assertIsNone(milestones.batch_labels([(runner, 3)], 1))
        for skipped, result in [(dict(job, practice=True), {}), (job, dict(winner=None)),
                                (dict(corp='past', runner='past'), outcome)]:
            milestones.attach(indexed, [{}, skipped], [{}, result])
            self.assertIsNone(corp.milestones)
            self.assertIsNone(runner.milestones)
        with self.assertRaisesRegex(ValueError, 'Missing'):
            milestones.attach(indexed, [{}, job], [{}, dict(winner='corp', reason='points')])
        with self.assertRaisesRegex(ValueError, 'misaligned'):
            milestones.attach(indexed, [{}, job], [{}, dict(outcome, winner='runner')])
        for bad in [[[3, 1, 0]], [[2, 2, 0]], [[2, 1, 0]]*2, [[0, 1, 0]], [[5, 1, 0]]]:
            outcome['milestones']['runner'] = bad
            with self.assertRaises(ValueError):
                milestones.attach(indexed, [{}, job], [{}, outcome])

    def test_mean_within_seat_then_across_present_seats_and_independent_censoring(self):
        net, _ = learner()
        head = milestones.Milestones(net, 'shared')
        with torch.no_grad():
            head.head.weight.zero_()
            head.head.bias.copy_(torch.tensor([0., 0., math.log(3), 0.]))
        labels = np.array([[1, 0, -1, -1], [0, -1, -1, -1], [-1, -1, 0, -1]], np.float32)
        x = torch.zeros(3, net.width)
        loss = head.loss(x, labels)
        self.assertAlmostEqual(loss.item(), milestones.WEIGHT * (math.log(2) + math.log(4)) / 2)
        stats = head.report()
        self.assertEqual(stats['scored']['choices'], 2)
        self.assertEqual(stats['stolen']['choices'], 1)
        self.assertAlmostEqual(stats['access']['brier'], .75**2, places=6)
        self.assertIsNone(stats['steal']['log_loss'])
        self.assertAlmostEqual(head.loss(x[:2], labels[:2]).item(), milestones.WEIGHT * math.log(2))

    def test_detached_matches_plain_ppo_including_optimizer_and_rng_but_shared_updates_policy(self):
        plain, original = learner()
        probe, optimizer = learner()
        shared, joint = learner()
        rng = torch.get_rng_state()
        head = milestones.configure(probe, 'detached', 'self', None, False)
        treatment = milestones.configure(shared, 'shared', 'self', None, False)
        self.assertTrue(torch.equal(rng, torch.get_rng_state()))
        for staged in [False, True]:
            baseline = update(plain, original, None, staged=staged)
            measured = update(probe, optimizer, head, staged=staged)
            report = measured.pop('milestones')
            self.assertEqual(report['access']['positives'], 1)
            self.assertEqual(report['stolen']['choices'], 2)
            self.assertEqual(measured, baseline)
            torch.testing.assert_close(plain.state_dict(), probe.state_dict(), atol=0, rtol=0)
            torch.testing.assert_close(original.state_dict(), optimizer.state_dict(), atol=0, rtol=0)
            update(shared, joint, treatment, staged=staged)
        self.assertFalse(torch.equal(plain.readout.out.weight, shared.readout.out.weight))
        self.assertTrue(head.optimizer.state)
        before = deepcopy(head.snapshot())
        update(probe, optimizer, head, practice=True)
        for field in ('head', 'optimizer'):
            torch.testing.assert_close(head.snapshot()[field], before[field], atol=0, rtol=0)

    def test_checkpoint_carries_separate_head_and_optimizer_and_rejects_wrong_ancestry(self):
        policy, optimizer = learner()
        head = milestones.Milestones(policy, 'shared')
        update(policy, optimizer, head)
        checkpoint = dict(metadata=dict(teacher_free=True, milestones_mode='shared'),
                          milestones=head.snapshot())
        restored = milestones.configure(policy, 'shared', 'league', checkpoint, False)
        for field in ('head', 'optimizer'):
            torch.testing.assert_close(restored.snapshot()[field], head.snapshot()[field], atol=0, rtol=0)
        self.assertFalse(milestones.configure(policy, 'shared', 'self', checkpoint, True).optimizer.state)
        with self.assertRaisesRegex(ValueError, 'ancestry'):
            milestones.configure(policy, 'shared', 'past', checkpoint, False, dict(metadata=dict(teacher_free=False)))
        with self.assertRaisesRegex(ValueError, 'Incompatible'):
            milestones.configure(policy, 'detached', 'self', checkpoint, False)
        del checkpoint['milestones']
        with self.assertRaisesRegex(ValueError, 'Missing'):
            milestones.configure(policy, 'shared', 'self', checkpoint, False)


if __name__ == '__main__':
    unittest.main()
