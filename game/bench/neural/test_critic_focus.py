"""Check the output-derivative partition against direct PPO loss gradients."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import critic_focus as cf
from learning import _host_batch
from seat_grad import counts, losses, reconstruct, trunk
from test_belief_loss import learner, seat


class CriticFocusTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_gradient_split_preserves_ppo_and_matches_direct_weighted_tail(self):
        net, _ = learner()
        seq = seat(1, labels=False)
        reconstruct(net.eval(), seq, 3)
        # Include a voluntary quiet row, a singleton, and a padded tail.
        masks = {id(seq): torch.tensor([True, False, False, True, False])}
        blocks = [(seq, 0), (seq, 3)]
        denom = counts(blocks, 3)
        params = trunk(net.train())

        def grad(x):
            return torch.cat([p.flatten() for p in torch.autograd.grad(x, params, retain_graph=True)])

        a, b, c, d, mechanics = cf.split_losses(net, blocks, 3, denom, masks)
        main, other, critic, effects = losses(net, blocks, 3, denom, cf.ENTROPY, cf.KL)
        torch.testing.assert_close(grad(a+b+c+d+mechanics), grad(main+other+critic+effects))
        inputs, hidden, targets, *_ = _host_batch(net, blocks, 3, True, False)
        value = net(*inputs, hidden=hidden, compute_belief=False)[1]
        weights = torch.tensor([.25, 1., 1., .25, 1., 0.])
        objective = .25 * ((value-targets[:, 0]).square() * weights).sum() / weights.sum()
        # Readout participates in policy gradients but not in the value loss.
        params = [p for p in params if p not in set(net.readout.parameters())]
        torch.testing.assert_close(grad((.25*c+d)*5/3.5), grad(objective))

    def test_per_seat_normalization_counts_only_unpadded_rows_across_halves(self):
        net, _ = learner()
        games = {i: [seat(s, labels=False) for s in (0, 1)] for i in range(2)}
        games[1][0].rows = games[1][0].rows[:3]
        g, totals, widths = cf.measure(net, games, [1, 0], length=3, batch=15, micro=2)
        self.assertEqual(totals.tolist(), [[[0, 0, 3], [1, 0, 4]], [[1, 0, 4], [1, 0, 4]]])
        self.assertEqual(len(widths), 2)
        self.assertEqual(sum(widths), 18)
        report = cf.describe(g, totals)
        self.assertAlmostEqual(report['other_weights'][0], 8/7.25, places=6)
        self.assertAlmostEqual(report['other_weights'][1], 10/8.5, places=6)
        self.assertEqual(report['by_seat']['both']['norms']['actor_quiet'], 0.)
        self.assertGreater(report['by_seat']['both']['norms']['critic_quiet'], 0.)


if __name__ == '__main__':
    unittest.main()
