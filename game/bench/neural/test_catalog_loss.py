"""E1415. Check a repeated opening in the padded tail of a real CPU PPO replay."""
from dataclasses import replace
from random import Random
from types import SimpleNamespace
import unittest

import numpy as np
import torch

import catalog_loss
from fork_surrogate import branch
import learning
from repeat_visits import Visits, widen


class StaticPolicy(torch.nn.Module):
    spec = dict(dimensions=dict(board=32, actions=36))
    effects = None
    device = torch.device('cpu')

    def forward(self, state, board, actions, **kwargs):
        return torch.tensor([[2., -1.]]).expand(len(state), 2), torch.zeros(len(state)), None, None


def fixture():
    visits = Visits()
    sequences = []
    for seat, n in enumerate((1, 17)):
        rows, behavior = [], []
        for _ in range(n):
            row = np.zeros(52+33+2*36, np.int16)
            row[:9] = [1, 2, 0, 0, seat, 1, 3, 2, 0]
            row[18] = row[85] = row[121] = 1
            flag = visits.observe((0, ('corp', 'runner')[seat]), row)
            score = widen(torch.tensor([[2., -1.]]), [flag]).log_softmax(1)[0].numpy()
            rows.append(row)
            behavior.append((float(score[0]), 0., np.zeros(1, np.float32)))
        seq = learning.Sequence(rows, 2*seat-1, behavior)
        learning.credit(seq, .8, .95)
        sequences.append(seq)
    pair = branch(score, 0, Random(0))
    args = SimpleNamespace(policy_logits=visits.prepare(sequences), batch=128, length=16,
                           belief_mode='none', entropy=.003, kl_penalty=0.)
    return sequences, args, pair


class CatalogueObjectives(unittest.TestCase):
    def test_one_changed_policy_term_after_visit_mixture_and_shuffling(self):
        sequences, args, pair = fixture()
        epoch = catalog_loss.PairedEpoch({(0, 16): (pair, 0., 1., -1.)})
        net = StaticPolicy()
        before = learning.epoch(net, None, sequences, args, Random(1), rl=True)
        after = epoch(net, None, sequences, args, Random(1), rl=True)
        self.assertEqual(epoch.passes, [1])
        self.assertEqual(before['choices'], 18)
        self.assertAlmostEqual(after.pop('policy_loss')-before.pop('policy_loss'),
                               2*(1-pair.mass)/18, delta=1.1e-5)
        self.assertEqual(before, after)
        with self.assertRaisesRegex(ValueError, 'Missing replay or PPO pass'):
            epoch.report()

    def test_reject_changed_extra_log_probability_or_played_future(self):
        sequences, args, pair = fixture()
        wrong = replace(pair, old=(pair.old[0], pair.old[1]-.5))
        epoch = catalog_loss.PairedEpoch({(0, 16): (wrong, 0., 1., -1.)})
        with self.assertRaisesRegex(ValueError, 'opening action probabilities'):
            epoch(StaticPolicy(), None, sequences, args, Random(1), rl=True)
        with self.assertRaisesRegex(ValueError, 'two-round forecast'):
            catalog_loss.stage(sequences, {(0, 16): (pair, 0., -1., 1.)})


if __name__ == '__main__':
    unittest.main()
