from pathlib import Path
import sys
import unittest
from random import Random

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_play import Seats, batch, create, resume, update, verify
from option_execution import Execution, RESET


class TurnLinkTest(unittest.TestCase):
    def test_reset_changes_only_second_turn_not_boundary_draw_or_credit(self):
        controls = [Execution(mode, 'draw') for mode in (2, RESET)]
        second = Random('draw/second')
        values = np.log([.05, .3, .45, .2])
        replacements = []
        for turn in (1, 1, 2, 2, 3, 4, 4, *range(6, 30)):
            held, reset = [clock.decide(turn, values) for clock in controls]
            self.assertEqual(held[1:], reset[1:])
            if held[1]:
                other = second.randrange(4)
            if turn in (2, 4) or (turn >= 7 and turn % 2):
                replacements.append(other != held[0])
                self.assertEqual(reset[0], other)
            else:
                self.assertEqual(held, reset)
        self.assertTrue(any(replacements))

    def test_one_common_batch_skipped_turn_and_roundtrip(self):
        # Two asynchronous histories in opposite orders with one skipped
        # round. Same conditional probabilities at the cold start.
        learners = [create(), create()]
        seats = [Seats(mode, head, 'pair', 2) for mode, (head, _) in zip((2, RESET), learners)]
        g = torch.Generator().manual_seed(1301)
        for ids, turns in [([1, 0], [2, 1]), ([0, 1], [2, 2]), ([1, 0], [5, 2])]:
            features = dict(context=torch.randn(2, 192, generator=g), moves=torch.randn(2, 3, 192, generator=g),
                            logits=torch.tensor([[.25, -.25, -torch.inf], [0., .1, .3]]),
                            base_value=torch.tensor([.1, -.25]))
            with torch.no_grad():
                for player in seats:
                    z, data = player.decide(ids, turns, features)
                    player.append(ids, [0, 2], [2, 3], data, z.log_softmax(1))
        outcomes = [dict(winner='corp'), dict(winner='runner')]
        left, right = [player.credited(outcomes)[0] for player in seats]
        a, b = batch(left), batch(right)
        for key in ('boundary', 'manager_returns', 'manager_advantage', 'old_manager_logp', 'old_logp'):
            self.assertTrue(torch.equal(a[key], b[key]))
        self.assertEqual(int(a['boundary'].sum()), 3)
        self.assertEqual(verify(learners[0][0], left)['error'], 0.)
        update(learners[0], left, 0)
        restored = resume(learners[0])
        with self.assertRaisesRegex(ValueError, 'Behavior replay mismatch'):
            update(restored, right, 1)
        # Generate a fresh one-step batch with the updated behavior before
        # comparing optimizer continuity against the restored learner.
        actor = Seats(2, learners[0][0], 'next', 2)
        with torch.no_grad():
            z, data = actor.decide([0, 1], [1, 1], features)
            actions = z.argmax(1).tolist()
            actor.append([0, 1], actions, [2, 3], data, z.log_softmax(1))
        fresh, _ = actor.credited(outcomes)
        for learner in (learners[0], restored):
            update(learner, fresh, 1)
        for p, q in zip(restored[0].parameters(), learners[0][0].parameters(), strict=True):
            self.assertTrue(torch.equal(p, q))


if __name__ == '__main__':
    unittest.main()
