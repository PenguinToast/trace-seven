"""The diagnostic must partition the actual masked PPO objective."""
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import numpy as np
import torch

from learning import batches, main_credit, update
from model import batch_rows
from seat_grad import alignment, effect_alignment, gradients, reconstruct, trunk
from test_belief_loss import learner, seat


class SeatGradientTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_split_gradients_sum_to_unclipped_ppo_with_padding_and_partial_batch(self):
        net, _ = learner()
        args = SimpleNamespace(length=3, batch=15, seed=17, bucket=True, entropy=.003, kl_penalty=.2)
        games = {i: [seat(s, labels=False) for s in range(2)] for i in range(2)}
        sequences = []
        for i, pair in games.items():
            for s, seq in enumerate(pair):
                sequences.append(seq)
                for j, row in enumerate(seq.rows):
                    row[5], row[7] = (s if j != 1 else 1-s), (2 if j != 2 else 3)
                self.assertEqual(main_credit(seq, net.spec, 0.).tolist(), [True, False, False, False, True])
                # Deliberately move likelihood ratios out of the clip band.
                seq.behavior[0] = (-4., *seq.behavior[0][1:])
                seq.advantages[0] = 1. if i else -1.
        g, counts, n = gradients(net, games, {0: 0, 1: 1}, args, micro_blocks=1)
        self.assertEqual(n, 2)
        np.testing.assert_array_equal(counts, np.tile([4, 5, 4, 2], (2, 2, 1)))
        self.assertTrue((g.norm(dim=-1) > 0).all())
        self.assertTrue(all(p.grad is None for p in net.parameters()))
        reference = torch.zeros(g.shape[-1])
        no_step = Mock()
        no_step.zero_grad.side_effect = net.zero_grad
        # Inspect the pre-clip gradient. The optimizer never mutates weights.
        with patch('torch.nn.utils.clip_grad_norm_'):
            for blocks in batches(sequences, args.length, args.batch, np.random.default_rng(args.seed), bucket=True):
                update(net, no_step, blocks, args.length, True, False,
                       args.entropy, args.kl_penalty, beliefs=False)
                reference += torch.cat([p.grad.flatten() for p in trunk(net)]) / n
        torch.testing.assert_close(g.sum((0, 1, 2)), reference, atol=1e-6, rtol=1e-4)

        args.mechanics_weight = 0.
        off, _, _ = gradients(net, games, {0: 0, 1: 1}, args, micro_blocks=1)
        torch.testing.assert_close(g[:, :, :3], off[:, :, :3])
        self.assertEqual(float(off[:, :, 3].norm()), 0.)
        self.assertEqual(effect_alignment(off)['actor'], [None, None])

    def test_opposite_half_uses_both_seats_without_reusing_an_actor_game(self):
        g = torch.zeros(2, 2, 4, 2)
        g[0, :, 0] = torch.eye(2)
        g[1, :, 1] = -torch.eye(2)
        g[0, :, 3, 0] = torch.tensor([0., 1.])
        g[1, :, 3, 1] = torch.tensor([1., 0.])
        self.assertEqual(effect_alignment(g)['disjoint'], [[1., 1.], [-1., -1.]])

    def test_behavior_memory_matches_full_seat_and_resets_between_seats(self):
        net, _ = learner()
        net.eval()
        for s in (1, 0):
            seq = seat(s, labels=False)
            reconstruct(net, seq, 2)
            self.assertTrue(np.all(seq.behavior[0][2] == 0))
            self.assertTrue(np.any(seq.behavior[2][2] != 0))
            self.assertTrue(np.any(seq.behavior[4][2] != 0))
            with torch.no_grad():
                logits, value, *_ = net(*batch_rows(seq.rows, 'cpu', net.spec), hidden=torch.zeros(1, net.width))
            chosen = logits.log_softmax(1)[range(len(seq.rows)), [int(r[2]) for r in seq.rows]]
            torch.testing.assert_close(chosen, torch.tensor([x[0] for x in seq.behavior]))
            torch.testing.assert_close(value, torch.tensor([x[1] for x in seq.behavior]))

    def test_disjoint_opposing_seats_do_not_share_deal_outcomes(self):
        g = torch.tensor([[[1., 0.], [0., 1.]], [[-1., 0.], [0., -1.]]])
        stats = alignment(g)
        self.assertEqual(stats['within'], [0., 0.])
        self.assertEqual(stats['cross_paired'], [-1., -1.])
        self.assertEqual(stats['cross_disjoint'], [0., 0.])
        self.assertIsNone(alignment(g * 0)['cross_all'])
