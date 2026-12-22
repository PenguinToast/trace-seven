"""Test live and auxiliary decisions before any batch is labeled."""
import unittest

import torch

from catalog_lines import Lines
from catalog_batch import SIDES, streams
from catalog_plan import totals
from repeat_visits import Visits
from test_fork_history import row


class Policy(torch.nn.Module):
    spec = None
    device = torch.device('cpu')

    def forward(self, state, board, actions, h, compute_belief):
        return torch.zeros(actions.shape[:2]), state[:, 2]/32, None, h+1


class BranchTest(unittest.TestCase):
    def setUp(self):
        self.lines = Lines(1, 'test', 0)
        self.t = self.lines.capture.rounds[0]
        self.reset()

    def reset(self):
        net = Policy()
        self.net = [(net, net)]
        self.visits = Visits()
        self.mem = {(0, s):torch.zeros(192) for s in SIDES}
        self.rng = streams(self.mem, 'test', None)
        self.choices = []

    def step(self, r):
        k = (0, SIDES[r[4]])
        answer, = self.lines.dispatch([k], [r], self.mem, self.rng, self.net, 1., self.visits)
        self.mem[k] = answer[3]
        self.choices.append(answer[0])
        self.assertEqual(r[2], -1)

    def completed(self, who):
        digest = self.lines.hashes[0].hexdigest()
        ends = [dict(deal=0, winner=who, steps=len(self.choices), passes=0, digest=digest)]
        return self.lines.checked(ends, [self.choices])

    def live(self):
        self.step(row(1, forced=True))
        self.step(row(self.t, 0))
        self.step(row(self.t))
        self.step(row(self.t+2))
        live = self.lines.live = self.completed('runner')
        self.lines.capture.finish(dict(trace=live['choices'], digests=[live['ends'][0]['digest']],
                                       ends=[dict(i=0, winner='runner')]))
        self.lines.reset()
        self.reset()
        self.step(row(1, forced=True))
        self.step(row(self.t, 0))

    def test_exact_separate_memories_and_terminal_on_alternative(self):
        self.live()
        self.mem[0,'runner'].fill_(6)
        self.mem[0,'corp'].fill_(9)
        self.step(row(self.t))
        self.assertTrue((self.mem[0,'corp'] == 1).all())
        self.assertTrue((self.mem[0,'runner'] == 2).all())
        self.step(row(self.t+2, reaction=True))
        self.step(row(self.t+2, forced=True))
        other = self.completed('corp')
        log, labels = self.lines.finish(other)
        pair, before, played, extra = labels[0, 1]
        self.assertEqual((before, played, extra), (self.t/32, (self.t+2)/32, -1.))
        self.assertNotEqual(pair.live, pair.extra)
        evidence = dict(pairs=[{}], live=self.lines.live, other=other, log=log)
        self.assertEqual(totals(evidence)['terminal'], dict(live=0, extra=1))
        log[0]['extra'] = 1.
        with self.assertRaisesRegex(ValueError, 'terminal fallback'):
            totals(evidence)

    def test_different_prefix_stops_before_fork(self):
        self.live()
        r = row(self.t)
        r[15] += 1
        with self.assertRaisesRegex(ValueError, 'Different opening'):
            self.step(r)


if __name__ == '__main__':
    unittest.main()
