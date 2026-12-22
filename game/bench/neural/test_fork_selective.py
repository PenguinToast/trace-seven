"""E1372. Selection may change simulation work, never live credit or chronology."""
import unittest
from unittest.mock import patch

import numpy as np
import torch

import fork_allocation
import fork_selective as selective
import fork_surrogate
import fork_update
from test_fork_update import history


def fixture():
    sequences, data, ends = [], [], []
    for i in range(5):
        result = 1 if i%2 else -1
        corp, runner = history(1, -result), history(2, result)
        sequences.extend((corp, runner))
        pair = fork_surrogate.Fork(1, 0, .75, (-.25, -1.5))
        root = dict(tick=3, offset=1, pair=pair, future=float(result), before=1/32)
        data.append(root if i != 2 else {})
        ends.append(dict(winner='runner' if result == 1 else 'corp'))
    return dict(data=data, ends=ends, replayed=[0, 1, 2]), sequences


class SelectionTest(unittest.TestCase):
    def test_padding_ties_and_illegal_outputs(self):
        logits = torch.tensor([[.2, .2, -.3], [2., 1., -torch.inf]])
        z = torch.tensor([[[0., 0.], [1., 2.], [0., 1.]], [[0., 1.], [2., 0.], [torch.nan, 0.]]])
        sizes = torch.tensor([3, 2])
        scores = selective.distances(logits, z, sizes)
        for i, n in enumerate(sizes):
            expected = fork_allocation.priority(logits[i, :n].double().numpy(), z[i, :n].double().numpy())
            self.assertAlmostEqual(scores[i].item(), expected[1], places=6)
        self.assertTrue(selective.distances(logits, z, sizes.flip(0)).isnan().all())
        logits[0, 1], logits[1, 0] = -torch.inf, torch.nan
        self.assertTrue(selective.distances(logits, z, sizes).isnan().all())

    def test_replay_uses_predecision_features_and_memory_only(self):
        class Policy(torch.nn.Module):
            device = torch.device('cpu')
            spec = dict(dimensions=dict(board=32, actions=36))

            def __init__(self):
                super().__init__()
                self.policy = torch.nn.Sequential(torch.nn.Identity())

            def forward(self, state, board, actions, hidden, compute_belief):
                if compute_belief:
                    raise AssertionError()
                z = actions.float()*hidden[:, None, :1]
                return self.policy(z).sum(2), None, None, None

        seq = history(1, 1)
        # One board row, two real moves, one training label.
        seq.rows[0] = np.pad(seq.rows[0], (0, 32+72+1))
        seq.rows[0][84] = 1
        seq.behavior[0][2][0] = 1
        policy = Policy().eval()
        start = selective.replay(policy, [(seq, 0)])
        self.assertGreater(start[0], 0)
        seq.rows[0][2:4], seq.rows[0][-1] = [0, -1], 45
        seq.result = -1
        seq.behavior[0] = (-10., .8, seq.behavior[0][2])
        np.testing.assert_array_equal(start, selective.replay(policy, [(seq, 0)]))
        seq.behavior[0][2][0] = 0
        self.assertEqual(selective.replay(policy, [(seq, 0)])[0], 0.)
        self.assertFalse(policy.policy[-1]._forward_pre_hooks)

    def test_ordinal_ties_and_replacements(self):
        live, seqs = fixture()
        with patch.object(selective, 'replay', return_value=np.array([1., 2., 1., 0.])):
            chosen = selective.allocate(None, live, seqs)
        self.assertEqual(chosen, [0, 1])
        small = selective.subset(live, [1, 4])
        self.assertEqual(small['replayed'], [0, 1, 2])
        self.assertIs(small['data'][4], live['data'][4])
        self.assertFalse(small['data'][0])
        self.assertTrue(live['data'][0])
        ids = selective.allocate(None, live, seqs, random_seed=10)
        self.assertEqual(ids, selective.allocate(None, live, seqs, random_seed=10))
        self.assertEqual(len(set(ids)), 2)
        self.assertNotIn(2, ids)
        for bad in [[1, 1], [2], [4, 0], [-1]]:
            with self.assertRaises(ValueError):
                selective.subset(live, bad)
        for values in [{}, {4: 0.}, {1: .8, 4: 0.}, {1: None}]:
            with self.assertRaises(ValueError):
                selective.stage(live, seqs, [1], values)

    def test_clipped_mixed_value_and_gradient_at_both_extremes(self):
        live, seqs = fixture()
        targets = {0: .7, 1: -.6, 3: -.4, 4: .4}
        full = fork_update.stage(seqs, selective.fork_arena.align(live, seqs, targets))
        single = fork_update.stage(seqs, selective.fork_arena.single(live, seqs), single_only=True)
        n = len(full.rows)
        for chosen in [[], [0, 1], list(targets)]:
            mixed = selective.stage(live, seqs, chosen, {i: targets[i] for i in chosen})
            pair_mask = torch.zeros(n, dtype=torch.bool)
            pair_mask[[3*i+2 for i in chosen]] = True
            for x in [-4., .5, 4.]:
                logits = torch.tensor([[0., x]]*n, requires_grad=True)
                logp = logits.log_softmax(1)
                ordinary = .1*logp[:, 0]
                ratio = (logp[:, 1]+.25).exp()
                adv = single.rows[:, 5]
                regular = torch.minimum(ratio*adv, ratio.clamp(.8, 1.2)*adv)
                reference = torch.where(pair_mask, fork_surrogate.surrogate(logp, ordinary, full.rows),
                                        torch.where(single.rows[:, 0] > 0, regular, ordinary))
                actual = fork_surrogate.surrogate(logp, ordinary, mixed.rows)
                torch.testing.assert_close(actual, reference, atol=0, rtol=0)
                expected, = torch.autograd.grad(reference.sum(), logits, retain_graph=True)
                gradient, = torch.autograd.grad(actual.sum(), logits)
                torch.testing.assert_close(gradient, expected, atol=0, rtol=0)


if __name__ == '__main__':
    unittest.main()
