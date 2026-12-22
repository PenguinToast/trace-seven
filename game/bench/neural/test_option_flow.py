"""Check two-turn marginal action statistics against exhaustive enumeration."""
import itertools
import json
from math import log
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_flow import Flow


class PlanFlow(unittest.TestCase):
    def setUp(self):
        self.prior = np.array([.4, .1, .2, .3])
        self.first = np.array([[.95, .05], [.6, .4], [.3, .7], [.1, .9]])
        self.flat = np.log([.5, .5])

    def test_chain_rule_matches_all_action_sequences(self):
        # With one hidden option, the full sequence law is a mixture
        # of products. Erasing it per decision yields a product of mixtures.
        menus = (self.first, self.first[:, ::-1], self.first[::-1], self.first)
        totals = dict(erased=0., collapsed=0., plain=0.)
        exact = dict(totals)
        probability = 0.
        for actions in itertools.product((0, 1), repeat=len(menus)):
            flow = Flow()
            mass = self.prior.copy()
            rival = dict.fromkeys(totals, 1.)
            for i, (menu, move) in enumerate(zip(menus, actions, strict=True)):
                prior = self.prior if i == 0 else self.prior[::-1]
                collapsed = np.exp(np.log(menu).mean(0))
                collapsed /= collapsed.sum()
                flow.observe(1+i//2, i == 0, np.log(prior), np.log(menu), np.log(collapsed),
                             self.flat, move)
                mass *= menu[:, move]
                rival['erased'] *= self.prior @ menu[:, move]
                rival['collapsed'] *= collapsed[move]
                rival['plain'] *= .5
            p = mass.sum()
            probability += p
            row = json.loads(json.dumps(flow.report(), allow_nan=False))
            self.assertEqual([row[k]['count'] for k in ('opening', 'later', 'next')], [1, 1, 2])
            self.assertEqual(row['opening']['erased_tv'], 0.)
            for k in totals:
                exact[k] += p*log(p/rival[k])
                totals[k] += p*sum(g[k+'_kl'] for g in row.values())
        self.assertAlmostEqual(probability, 1.)
        for k in totals:
            self.assertGreater(exact[k], 0.)
            self.assertAlmostEqual(totals[k], exact[k], places=12)

    def test_observe_action_only_after_current_menu_and_reset_on_gap(self):
        actors = (Flow(), Flow())
        for i, actor in enumerate(actors):
            actor.observe(2, True, np.log(self.prior), np.log(self.first), self.flat, self.flat, i)
        self.assertEqual(actors[0].report(), actors[1].report())
        for i, actor in enumerate(actors):
            actor.observe(2, False, None, np.log(self.first), self.flat, self.flat, 1)
            post = self.prior*self.first[:, i]
            displacement = (post/post.sum()-self.prior) @ self.first
            self.assertAlmostEqual(actor.report()['later']['erased_tv'], np.abs(displacement).sum()/2)
            original = actor.report()['opening']
            actor.observe(5, True, np.log(self.prior), np.log(self.first), self.flat, self.flat, 0)
            self.assertEqual(actor.report()['opening'], {k: 2*v for k, v in original.items()})
            self.assertEqual(actor.report()['next']['count'], 0)

    def test_rare_moves_and_unequal_menu_widths(self):
        actor = Flow()
        prior = np.log(self.prior).astype('f')
        actor.observe(3, True, prior, np.log(self.first).astype('f'), self.flat, self.flat, 0)
        menu = np.log([.2, .3, .5])
        actor.observe(4, False, prior, np.tile(menu, (4, 1)), menu, np.array([0., -900., -1000.]), 2)
        row = actor.report()['next']
        self.assertAlmostEqual(row['erased_tv'], 0.)
        self.assertAlmostEqual(row['collapsed_kl'], 0.)
        self.assertAlmostEqual(row['plain_tv'], .8)
        self.assertAlmostEqual(row['plain_kl'], 770. + np.exp(menu) @ menu)

    def test_reject_stale_boundaries_and_invalid_legal_rows(self):
        actor = Flow()
        args = [1, True, np.log(self.prior), np.log(self.first), self.flat, self.flat, 0]
        for idx, value in [(0, 0), (1, False), (2, np.zeros(4)), (3, np.zeros((4, 1))),
                           (3, np.log(self.first[:3])), (4, np.full(2, np.nan)),
                           (5, np.array([0., -np.inf])), (6, 2)]:
            bad = args.copy()
            bad[idx] = value
            with self.assertRaises(ValueError):
                actor.observe(*bad)
        actor.observe(*args)
        for turn, first in ((2, True), (3, False), (4, False)):
            with self.assertRaises(ValueError):
                actor.observe(turn, first, *args[2:])
        self.assertEqual(sum(r['count'] for r in actor.report().values()), 1)


if __name__ == '__main__':
    unittest.main()
