"""A split must use the original seat's draws and pre-action memory."""
import json
import random
import unittest

import torch

from natural_drift import diagnose, frames
from test_natural_prefix import row


class Probe:
    device = torch.device('cpu')
    width = 1
    spec = dict(dimensions=dict(board=32, actions=36))

    def __init__(self):
        self.before = []

    def __call__(self, state, board, actions, hidden):
        self.before.append(hidden.item())
        return torch.zeros(1, actions.size(1)), None, None, hidden + 1


class Drift(unittest.TestCase):
    def test_refill_ties_then_shrinking_batch(self):
        found = frames([2, 4, 2, 1, 4, 2], {3: 0, 4: 2, 5: 0}, 3)
        self.assertEqual(found[3], dict(tick=2, batch=3, row=0))
        self.assertEqual(found[4], dict(tick=4, batch=2, row=1))
        self.assertEqual(found[5], dict(tick=3, batch=3, row=0))

    def test_singleton_draws_and_both_precision_probes_share_state(self):
        rows = [dict(i=2, side=side, row=row(int(side == 'runner'), i, size))
                for i, (side, size) in enumerate([('runner', 1), ('corp', 1), ('runner', 2)])]
        net = Probe()
        result = diagnose(net, dict(games=3, seed='test'), 2, rows, [[0, 0, 1], [0, 0, 0]])
        rng = random.Random(json.dumps([1301, 'test', 2, 'runner']))
        rng.getrandbits(24)
        self.assertEqual(result['draw'], rng.getrandbits(24)*2.**-24)
        self.assertEqual(net.before, [0, 0, 1, 1])
        self.assertEqual(result['earlier_mismatches'], [])
        self.assertEqual(result['bf16_step']['cdf'], .5)


if __name__ == '__main__':
    unittest.main()
