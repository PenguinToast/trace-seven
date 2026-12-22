"""E1308. Analytical checks for action attribution with latent plans."""
from copy import deepcopy
from math import log2
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_attribution import attribution, combine
from test_plan_dependence import append, player


def marginal(actor, odds=1.):
    fixed = deepcopy(actor.head)
    with torch.no_grad():
        fixed.preference.zero_()
        fixed.bias[:2].fill_(torch.tensor(odds).log())
    return fixed


def action(odds):
    return (.8*odds+.2)/(1+odds)


def divergence(p, q):
    return p*log2(p/q)+(1-p)*log2((1-p)/(1-q))


class AttributionTest(unittest.TestCase):
    def test_redraw_uses_opener_once_then_only_second_turn_evidence(self):
        actor = player(2)
        for i, (turn, move) in enumerate(((1, 0), (1, 0), (2, 1), (2, 0))):
            append(actor, turn, move, [.8, .2], [.2, .8], opening=not i)
        actor.credited([dict(winner='runner')])
        report = attribution(actor, marginal(actor, 2.))
        # Action 0 multiplies the odds of the first pair of codes by 4.
        # Action 1 divides by 4. The held code sees all observations.
        # On turn 2 redraw returns to opening odds 3 even though the
        # current manager favors the other pair by a factor of 3.
        p = list(map(action, [3, 12, 48, 12]))
        for name, q in [('parent', [.5]*4), ('fixed', list(map(action, [2, 8, 32, 8]))),
                        ('redraw', list(map(action, [3, 12, 3, .75])))]:
            for stage, ix in [('first', [0]), ('later', [1]), ('next', [2, 3]), ('all', range(4))]:
                row = report[stage][name]
                tv = sum(abs(p[i]-q[i]) for i in ix)
                bits = sum(divergence(p[i], q[i]) for i in ix)
                self.assertAlmostEqual(row['sum_tv'], tv)
                self.assertAlmostEqual(row['tv'], tv/len(ix))
                # The sum uses four FP32 log-softmax outputs before
                # normalization in FP64. The reference uses exact odds.
                self.assertAlmostEqual(row['sum_kl_bits'], bits, delta=1e-7)
                self.assertAlmostEqual(row['kl_bits_per_window'], bits, delta=1e-7)
                self.assertAlmostEqual(row['kl_bits'], bits/len(ix))

    def test_conditional_chain_rule_equals_enumerated_joint(self):
        # Uniform manager with identical single-turn marginals either way.
        # Remembering a plan makes repeats likelier, revealing dependence
        # in the joint even though each marginal alone has zero KL.
        expected = 0.
        for move in (0, 1):
            actor = player(2)
            with torch.no_grad():
                actor.head.preference.zero_()
            for t in (1, 2):
                append(actor, t, move, [.8, .2], [.2, .8])
            score = attribution(actor, marginal(actor))
            self.assertAlmostEqual(score['first']['redraw']['tv'], 0.)
            self.assertAlmostEqual(score['all']['fixed']['sum_kl_bits'], 0.)
            expected += .5*score['all']['redraw']['sum_kl_bits']
        joint = [.34, .16, .16, .34]
        self.assertAlmostEqual(expected, sum(p*log2(p/.25) for p in joint))

    def test_window_and_opportunity_denominators_with_skips_and_padding(self):
        first = player(2)
        append(first, 1, 0, [.8, .2], [.2, .8], opening=True)
        append(first, 2, 1, [.8, .2], [.2, .8])
        a = attribution(first, marginal(first))
        other = player(2)
        append(other, 1, 2, [.2, .3, .5], [.2, .3, .5], opening=True)
        append(other, 4, 1, [.5, .5], [.5, .5], opening=True)
        b = attribution(other, marginal(other))
        self.assertIsNone(b['next']['parent']['tv'])
        self.assertEqual(b['next']['parent']['kl_bits_per_window'], 0.)
        self.assertAlmostEqual(b['all']['fixed']['sum_kl_bits'], 0.)
        self.assertGreater(b['all']['parent']['sum_kl_bits'], 0.)
        joined = combine([a, b])
        self.assertEqual(joined['first']['count'], 3)
        self.assertEqual(joined['all']['count'], 4)
        self.assertAlmostEqual(joined['next']['redraw']['tv'], a['next']['redraw']['tv'])
        bits = a['all']['redraw']['sum_kl_bits']
        self.assertGreater(bits, 0.)
        self.assertAlmostEqual(joined['all']['redraw']['kl_bits_per_window'], bits/3)
        self.assertAlmostEqual(joined['all']['redraw']['kl_bits'], bits/4)

    def test_reject_wrong_behavior_or_other_interventions(self):
        actor = player(2)
        append(actor, 1, 0, [.8, .2], [.2, .8], opening=True)
        with self.assertRaisesRegex(ValueError, 'Hold actor'):
            attribution(player('reset'), marginal(actor))
        with self.assertRaisesRegex(ValueError, 'fixed manager'):
            attribution(actor, actor.head)
        changed = marginal(actor)
        with torch.no_grad():
            changed.action.zero_()
        with self.assertRaisesRegex(ValueError, 'same executor'):
            attribution(actor, changed)
        actor.records[0][0]['old_logp'] += 1
        with self.assertRaisesRegex(ValueError, 'Behavior changed'):
            attribution(actor, marginal(actor))


if __name__ == '__main__':
    unittest.main()
