"""Gradient scaling, optimizer ownership and replay clock for E1004."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from anchor_memory import loss, Memory
from anchor_refresh import Penalty, Replay, partitions
from test_anchor_memory import CONFIG, POLICY, learner, sample


class ReplayTests(unittest.TestCase):
    def setUp(self):
        self.history = Memory(**CONFIG)
        for i in range(4):
            self.history = self.history.accept(i, POLICY, *sample())
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(1004)
            self.net = learner()

    def test_refresh_matches_joint_objective_before_clip_and_preserves_buffers(self):
        other = deepcopy(self.net)
        groups = [torch.optim.AdamW(m.parameters(), lr=3e-6) for m in (self.net, other)]
        chunks = self.history.draw(4, 4, pass_index=0)
        for step in range(2):
            for g in groups:
                g.zero_grad(set_to_none=True)
            # Use a fresh objective that touches every parameter, including
            # the unrelated heads. Only the historical term is policy-only.
            def fresh(net):
                return sum(p.square().sum() for p in net.parameters())*.01
            fresh(self.net).backward()
            original = [(p.grad, p.grad.clone()) for p in self.net.parameters()]
            held = Penalty.measure(self.net, chunks)
            held.add(0.)
            for p, (buffer, old) in zip(self.net.parameters(), original, strict=True):
                self.assertIs(p.grad, buffer)
                self.assertTrue(torch.equal(p.grad, old))
            held.add(.1)
            (fresh(other)+.1*loss(other, chunks)).backward()
            for p, q, (buffer, _) in zip(self.net.parameters(), other.parameters(), original, strict=True):
                self.assertIs(p.grad, buffer)
                torch.testing.assert_close(p.grad, q.grad, atol=1e-6, rtol=1e-5)
            for net, opt in zip((self.net, other), groups, strict=True):
                torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
                opt.step()
            for p, q in zip(self.net.parameters(), other.parameters(), strict=True):
                torch.testing.assert_close(p, q)
                self.assertEqual(int(groups[0].state[p]['step']), step+1)

    def test_two_disjoint_refreshes_and_one_contribution_per_delivery(self):
        run = Replay(self.history, 4, 0, 5, .03)
        self.assertEqual(tuple(run.refresh[0]+run.refresh[2]), self.history.draw(4, 128, pass_index=0))
        with self.assertRaises(ValueError):
            run.finish()
        for i in range(5):
            for p in self.net.parameters():
                p.grad = torch.zeros_like(p)
            prev = run.penalty
            run.apply(self.net)
            self.assertEqual(prev is not run.penalty, i in (0, 2))
            for p, grad in zip(run.penalty.params, run.penalty.gradients, strict=True):
                torch.testing.assert_close(p.grad, .015*grad)
        self.assertEqual(run.finish()['blocks'], 8)
        with self.assertRaises(ValueError):
            run.apply(self.net)

    def test_every_step_has_a_bounded_lag_for_full_and_initial_history(self):
        for steps in (187, 198, 204, 210):
            for size in (16, 32, 128):
                pool = list(range(size))
                assigned = partitions(pool, steps)
                self.assertEqual(sum(assigned.values(), []), pool)
                limits = [*assigned, steps]
                self.assertEqual(limits[0], 0)
                self.assertTrue(all(0 < b-a <= 16 for a,b in zip(limits, limits[1:])))
                self.assertTrue(all(assigned.values()))

    def test_long_first_update_uses_every_chunk_before_repeating(self):
        pool = tuple(range(16))
        assigned = partitions(pool, 257)
        self.assertEqual(sum(assigned.values(), ()), (*pool, 0))
        self.assertEqual(max(b-a for a, b in zip(assigned, [*assigned, 257][1:])), 16)

    def test_unpopulated_buffer_and_wrong_delivery(self):
        run = Replay(Memory(**CONFIG), 0, 1, 1, .3)
        run.apply(self.net)
        self.assertEqual(run.finish()['costs'], [])
        populated = Replay(self.history, 4, 1, 2, .1)
        with self.assertRaises(ValueError):
            populated.apply(self.net)
        with self.assertRaises(ValueError):
            Replay(self.history, 4, 0, 200, 6.)


if __name__ == '__main__':
    unittest.main()
