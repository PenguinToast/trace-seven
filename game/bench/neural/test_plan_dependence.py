"""Fixed-history interventions, Bayesian carry and reset for E1305."""
from math import log2
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_execution import RESET
from option_play import Seats
from option_policy import Options
from plan_dependence import dependence, on_menus


def player(mode, games=1):
    # Two pairs of identical options. A .75 prior for the first pair on
    # opening rows. Later manager suggestions point the other way.
    head = Options(4)
    with torch.no_grad():
        head.action[1:].copy_(torch.eye(4))
        head.preference[:2, 0] = torch.tensor(3.).log()
    return Seats(mode, head, 'diagnostic', games)


@torch.no_grad()
def append(seats, turn, action, left, right, *, game=0, opening=False):
    moves = torch.tensor([left, left, right, right]).T.log()
    x = torch.tensor([[1. if opening else -1., 0., 0., 0.]])
    features = dict(context=x, moves=moves[None], logits=torch.zeros(1, len(left)),
                    base_value=torch.zeros(1))
    logits, record = seats.decide([game], [turn], features)
    seats.append([game], [action], [len(left)], record, logits.log_softmax(1))


def binary_entropy(p):
    return -p*log2(p) - (1-p)*log2(1-p)


def bits(p):
    # Two binary executors with probabilities .8 and .2 for action zero.
    return binary_entropy(.8*p+.2*(1-p)) - binary_entropy(.8)


class DependenceTest(unittest.TestCase):
    def test_switch_same_history_and_common_draw(self):
        actor = player(2)
        append(actor, 1, 1, [.5, .25, .25], [.25, .25, .5], opening=True)
        actor.credited([dict(winner='runner')])
        report = dependence(actor)
        # Moving mass between endpoints displaces both CDF boundaries.
        # Four out of six pairs differ. The common draw changes twice as
        # often as it would under a coupling that minimizes disagreement.
        first = report['first']
        self.assertAlmostEqual(first['pair_tv'], .25*4/6)
        self.assertAlmostEqual(first['draw_change'], .5*4/6)
        self.assertAlmostEqual(first['carry_reset_tv'], .125)
        self.assertEqual(report['later']['count'], 0)
        self.assertIsNone(report['next']['history_bits'])
        # The alternative has identical executors. Its manager can still
        # favor a code very strongly without changing a single action.
        other = Options(4)
        with torch.no_grad():
            other.bias[0] = 20.
        example = on_menus(actor, other)['first']
        for key in ('pair_tv', 'draw_change', 'bits'):
            self.assertAlmostEqual(example[key], 0.)
        self.assertNotIn('history_bits', example)
        self.assertEqual(dependence(actor), report)

    def test_evidence_precedes_action_and_reset_happens_only_once(self):
        left, right = [.8, .2], [.2, .8]
        for mode in (2, RESET):
            actor = player(mode)
            for i, (turn, action) in enumerate([(1, 0), (1, 1), (2, 0), (2, 1)]):
                append(actor, turn, action, left, right, opening=not i)
            actor.credited([dict(winner='corp')])
            r = dependence(actor)
            self.assertAlmostEqual(r['first']['history_bits'], bits(.75))
            # Earlier observation 0 multiplies the odds by four. Action 1
            # then exactly cancels this evidence before the second turn.
            self.assertAlmostEqual(r['later']['history_bits'], bits(12/13))
            expected = (bits(.5)+bits(.8))/2 if mode == RESET else (bits(.75)+bits(12/13))/2
            self.assertAlmostEqual(r['next']['executor_bits'], expected)
            self.assertAlmostEqual(r['next']['history_bits'], 0. if mode == RESET else expected)
            self.assertAlmostEqual(r['all']['bits'], bits(.5))

    def test_weight_by_opportunity_and_restart_on_new_games_and_skips(self):
        actor = player(2, games=3)
        for t in (1, 2, 2):
            append(actor, t, 0, [.8, .2], [.2, .8], opening=t == 1)
        append(actor, 6, 0, [.5, .3, .2], [.5, .3, .2], opening=True)
        append(actor, 3, 0, [.8, .2], [.2, .8], game=1, opening=True)
        actor.credited([dict(winner='corp')]*3)
        r = dependence(actor)
        self.assertEqual([r[k]['count'] for k in ('first', 'later', 'next', 'all')], [3, 0, 2, 5])
        self.assertAlmostEqual(r['first']['history_bits'], 2*bits(.75)/3)
        self.assertAlmostEqual(r['all']['pair_tv'], .6*(4/6)*(4/5))
        actor.records[0][-1]['boundary'].fill_(False)
        with self.assertRaisesRegex(ValueError, 'boundaries'):
            dependence(actor)

    def test_reject_behavior_after_update(self):
        actor = player(2)
        append(actor, 1, 0, [.8, .2], [.2, .8], opening=True)
        with torch.no_grad():
            actor.head.action.zero_()
        with self.assertRaisesRegex(ValueError, 'Behavior changed'):
            dependence(actor)


if __name__ == '__main__':
    unittest.main()
