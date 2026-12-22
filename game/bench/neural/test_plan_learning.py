"""Matched PPO clocks and the no-plan control for E1305."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_learning as trial


class PlanLearning(unittest.TestCase):
    def test_two_balanced_passes_with_shuffled_remainder(self):
        batches = list(trial.minibatches(103, 7))
        n = trial.BATCHES
        self.assertEqual(len(batches), 2*n)
        self.assertEqual(batches, list(trial.minibatches(103, 7)))
        self.assertNotEqual(batches[:n], batches[n:])
        for epoch in (batches[:n], batches[n:]):
            self.assertEqual(sorted(sum(epoch, [])), list(range(103)))
            self.assertEqual(set(map(len, epoch)), {6, 7})

    def test_plain_keeps_only_the_shared_gradient_before_clipping(self):
        net, opt = trial.pilot.create()
        for param in net.parameters():
            param.grad = torch.full_like(param, 1.e6)
        for param in (net.action, net.value, net.offset):
            param.grad[0].fill_(.001)
        trial.restrict(net)
        self.assertLess(torch.nn.utils.clip_grad_norm_(net.parameters(), 1.), .1)
        opt.step()
        trial.check_plain(net)
        for param in (net.action, net.value, net.offset):
            self.assertTrue(torch.all(param[0] < 0))
        x, z = torch.randn(4, 192), torch.randn(4, 3, 192)
        output = net(x[:1].expand_as(x), z[:1].expand_as(z), torch.zeros(4, 3),
                     torch.zeros(4), torch.arange(4))
        for y in output:
            self.assertTrue(torch.equal(y, y[:1].expand_as(y)))


if __name__ == '__main__':
    unittest.main()
