"""A detached probe must leave the playing policy and AdamW state untouched."""
from copy import deepcopy
from pathlib import Path
import random
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit, epoch
from model import Policy

SPEC = dict(version=2, cardIds=['azef_protocol', 'hedge_fund', 'sure_gamble'],
            dimensions=dict(state=48, board=32, actions=36))


def seat(side, labels=True):
    rows, history = [], []
    for i, count in enumerate((2, 3, 2, 1, 3)):
        row = np.zeros(4 + 48 + 4*32 + count*36 + 4, dtype=np.int16)
        row[:5] = [4, count, i % count, 0, side]
        row[4+5] = 7 - i
        board = row[52:52+4*32].reshape(4, 32)
        board[:, :2] = [[1, 1], [3, 2], [0, 14], [0 if side else 1, 16]]
        board[3, 21] = 3
        actions = row[52+4*32:-4].reshape(count, 36)
        actions[:, 1] = [1, 2, 4][:count]
        row[-4:] = -1
        if labels:
            row[-4 + (1-side)] = 0
            if side:
                row[-1] = 0
        rows.append(row)
        history.append((-np.log(count), .1, np.full(16, i / 10, dtype=np.float32)))
    seq = Sequence(rows, 1 - 2*side, history)
    credit(seq, .8, .95)
    return seq


def learner():
    torch.manual_seed(11)
    net = Policy(SPEC, width=16, depth=2, mechanics=True)
    with torch.no_grad():
        # Make the probe clip on every labeled batch. Joint clipping would
        # rescale even a correctly detached policy gradient in this fixture.
        net.belief[0].bias.fill_(5.)
        net.belief[-1].weight.fill_(.1)
    trunk = [p for k, p in net.named_parameters() if not k.startswith('belief.')]
    optimizer = torch.optim.AdamW([dict(params=trunk), dict(params=net.belief.parameters())],
                                  lr=.001, fused=True)
    return net, optimizer


def train(net, optimizer, mode, rl, labels=True, legacy=False):
    args = SimpleNamespace(length=2, batch=4, entropy=.003, kl_penalty=.2,
                           beliefs=legacy, belief_mode=mode)
    return epoch(net, optimizer, [seat(0, labels), seat(1, labels)], args, random.Random(2), rl=rl)


class BeliefTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def test_detached_preserves_every_nonprobe_parameter_and_moment(self):
        for rl in (False, True):
            with self.subTest(rl=rl):
                base, opt = learner()
                probe, other = learner()
                for _ in range(2):
                    plain = train(base, opt, 'none', rl)
                    metrics = train(probe, other, 'detached', rl)
                    self.assertNotIn('belief_brier', plain)
                    self.assertIn('belief_brier', metrics)
                    self.assertEqual(plain, {k: metrics[k] for k in plain})
                    for (name, a), b in zip(base.named_parameters(), probe.parameters(), strict=True):
                        if name.startswith('belief.'):
                            self.assertIsNone(a.grad)
                            self.assertNotIn(a, opt.state)
                            continue
                        self.assertTrue(torch.equal(a, b), name)
                        self.assertEqual(opt.state[a].keys(), other.state[b].keys())
                        for key, value in opt.state[a].items():
                            self.assertTrue(torch.equal(value, other.state[b][key]), (name, key))
                self.assertEqual(int(opt.state[base.effects[-1].weight]['step']), 6)
                self.assertFalse(torch.equal(base.belief[-1].weight, probe.belief[-1].weight))
                norm = sum(p.grad.square().sum() for p in probe.belief.parameters()).sqrt()
                self.assertAlmostEqual(float(norm), 1., places=5)
                # Masked practice batches must not advance probe momentum.
                head = [(p.clone(), deepcopy(other.state[p])) for p in probe.belief.parameters()]
                train(probe, other, 'detached', rl, labels=False)
                for p, (saved, state) in zip(probe.belief.parameters(), head, strict=True):
                    self.assertIsNone(p.grad)
                    self.assertTrue(torch.equal(p, saved))
                    for key, value in state.items():
                        self.assertTrue(torch.equal(value, other.state[p][key]))

    def test_shared_reaches_encoder_and_legacy_defaults_match(self):
        for rl in (False, True):
            with self.subTest(rl=rl):
                shared, opt = learner()
                features = []

                def capture(module, inputs):
                    inputs[0].retain_grad()
                    features.append(inputs[0])

                shared.belief.register_forward_pre_hook(capture)
                expected = train(shared, opt, 'shared', rl)
                self.assertTrue(features)
                self.assertTrue(all(x.grad is not None and x.grad.abs().sum() > 0 for x in features))
                legacy, old = learner()
                self.assertEqual(expected, train(legacy, old, None, rl, legacy=rl))
                for a, b in zip(legacy.parameters(), shared.parameters(), strict=True):
                    self.assertTrue(torch.equal(a, b))
        self.assertNotIn('belief_brier', train(*learner(), None, True))


if __name__ == '__main__':
    unittest.main()
