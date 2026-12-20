"""The Runner mechanics clock may change future supervision only."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from effect_clock import retarget
from learning import Sequence, credit, update
from model import CHANGES
from resident import Resident
from test_belief_loss import SPEC, learner, seat


def history(side, size):
    sample = seat(side)
    seq = Sequence([], sample.result, [])
    for i in range(size):
        # The fourth eligible source can reach both targets only by
        # crossing a recurrent block boundary. All other rows are forced.
        example = 1 if i in (0, 2, 4, 15, 16, 18) else 3
        row = sample.rows[example].copy()
        # The first redirection changes the state but none of the 14
        # mechanics coordinates. The receipt must distinguish these cases.
        # Reverse the final change so both targets cannot land on the
        # same saturated side of smooth L1 at the block boundary.
        row[4+5] = {2: 1, 18: 0}.get(i, i)
        row[4+1] = i % 2
        seq.rows.append(row)
        seq.behavior.append(sample.behavior[example])
    seq.rows[-1][3] = seq.result
    credit(seq, .8, .95)
    return seq


class EffectClockTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def setUp(self):
        # The adjacent short Runner history would supply extra voluntary
        # decisions if the implementation looked across game boundaries.
        self.seqs = [history(1, 19), history(1, 3), history(0, 19)]
        a, b, c = self.seqs
        self.blocks = [(a, 16), (c, 0), (a, 0), (b, 0), (c, 16)]

    def stage(self):
        return Resident(self.seqs, SPEC, 16, 'cpu')

    def test_redirects_use_the_same_sources_and_preserve_all_policy_inputs(self):
        stock = self.stage()
        before = stock.gather(self.blocks, 16, True)
        digests = set()
        for mode, indices, changed in [('first', [2, 4, 15, 16], 2), ('second', [4, 15, 16, 18], 4)]:
            with self.subTest(mode=mode):
                host = self.stage()
                receipt = retarget(host, mode)
                expected = stock.info.clone()
                expected[[0, 2, 4, 15], 5] = torch.tensor(indices)
                self.assertTrue(torch.equal(expected, host.info))
                self.assertEqual(receipt['mode'], mode)
                self.assertEqual(receipt['eligible'], 4)
                self.assertEqual(receipt['redirected'], 3 if mode == 'first' else 4)
                self.assertEqual(receipt['changed'], changed)
                digest = sha256(expected[:, 5].numpy().astype('<i8').tobytes()).hexdigest()
                self.assertEqual(receipt['sha256'], digest)
                self.assertEqual(retarget(self.stage(), mode), receipt)
                digests.add(receipt['sha256'])

                after = host.gather(self.blocks, 16, True)
                # State, board, actions, hidden, credit, move, validity,
                # padding and hidden-card labels must all remain identical.
                torch.testing.assert_close(after[:4]+after[5:], before[:4]+before[5:], atol=0, rtol=0)
                expected_after = before[4].clone()
                expected_after[[32, 34, 36, 47]] = stock.states[indices]
                self.assertTrue(torch.equal(after[4], expected_after))
                moved = (after[4][:, CHANGES] != before[4][:, CHANGES]).any(1)
                self.assertEqual(int(moved.sum()), changed)
                self.assertTrue(after[5][moved].all())
        self.assertEqual(len(digests), 2)

    def test_refuses_overwriting_clock_or_mixing_seats_before_redirecting(self):
        host = self.stage()
        retarget(host, 'first')
        prior = host.info.clone()
        with self.assertRaisesRegex(ValueError, 'original'):
            retarget(host, 'second')
        self.assertTrue(torch.equal(host.info, prior))
        host = self.stage()
        prior = host.info.clone()
        host.states[3, 0] = 0
        with self.assertRaisesRegex(ValueError, 'seat'):
            retarget(host, 'first')
        self.assertTrue(torch.equal(host.info, prior))

    def test_only_the_mechanics_objective_changes_before_the_optimizer_step(self):
        net, optimizer = learner()

        def gradients(mode):
            host = self.stage()
            retarget(host, mode)
            totals = update(net, optimizer, self.blocks, 16, rl=True, amp=False,
                            resident=host, backward_only=True)
            return totals, net.policy[-1].weight.grad.clone(), net.effects[-1].weight.grad.clone()

        first, p1, e1 = gradients('first')
        second, p2, e2 = gradients('second')
        # update returns the mechanics sum at index 8. No clipped update
        # runs between passes, so the policy-only gradients must match.
        torch.testing.assert_close(first[:8], second[:8], atol=0, rtol=0)
        torch.testing.assert_close(p1, p2, atol=0, rtol=0)
        self.assertNotEqual(float(first[8]), float(second[8]))
        self.assertTrue(torch.isfinite(e1).all() and torch.isfinite(e2).all())
        self.assertFalse(torch.equal(e1, e2))


if __name__ == '__main__':
    unittest.main()
