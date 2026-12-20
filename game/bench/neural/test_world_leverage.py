"""Exact two-draw sensitivity and rejected proposal bookkeeping."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from world_leverage import values
from world_leverage_report import measure, summary


class LeverageTests(unittest.TestCase):
    def test_pair_weighting_and_switches_on_identical_roots(self):
        # Only one unordered pair clears the threshold. A single positive
        # estimate, however large, never overrides an opposing estimate.
        row = dict(pairs=[[0, .3], [0, .1]] + [[0, -.05]]*6,
                   weights=[1000., 300.] + [-500.]*6, legal=[0, 2], learned=[1, 0])
        observed = measure(row)
        self.assertEqual((observed['reversal'], observed['strong'], observed['variable']), (1, 1, 1))
        self.assertAlmostEqual(observed['legal_p'], 1/28)
        self.assertAlmostEqual(observed['learned_p'], 1.)
        self.assertAlmostEqual(observed['action_tv'], 27/28)
        self.assertEqual((observed['changed_pair'], observed['changed_action']), (1, 1))
        invariant = measure(dict(row, pairs=[[0, .08]]*8))
        self.assertEqual(invariant['changed_action'], 0)
        self.assertEqual(invariant['legal_p'], 0.)
        self.assertEqual(invariant['both_positive_legal_p'], 1.)
        self.assertEqual(invariant['margin_legal_p'], 0.)
        self.assertEqual(observed['margin_legal'], 1)
        self.assertEqual(observed['mean_legal'], 1)
        self.assertEqual(observed['both_positive_legal'], 0)
        self.assertGreater(invariant['pair_tv'], .95)

    def test_preserve_proposal_indices_around_rejected_branches(self):
        root = dict(deal=2, side='corp')
        rows = [dict(root, index=1, pairs=[None]*8),
                dict(root, index=2, pairs=[[1, -1], None, [-1, 1]]),
                dict(root, index=3, pairs=[[-1, 1]]*8)]
        net = torch.nn.Identity()
        net.width, net.device = 1, 'cpu'
        values(net, {(2, i, 'corp'): torch.zeros(1) for i in (2, 3)}, rows)
        self.assertIsNone(measure(rows[0]))
        self.assertIsNone(measure(rows[1]))
        self.assertEqual(rows[1]['pairs'], [[1, -1], None, [-1, 1]])
        self.assertEqual(rows[2]['pairs'], [[-1, 1]]*8)

    def test_repeating_observations_does_not_create_new_games(self):
        roots = [(('a', 3), dict(action_tv=.2)), (('b', 3), dict(action_tv=.4))]
        result = summary(roots*4 + [(('b', 4), None)])
        self.assertEqual((result['attempts'], result['complete'], result['games']), (9, 8, 2))
        self.assertAlmostEqual(result['action_tv'], .3)
        self.assertAlmostEqual(result['action_tv95'][0], .104)
        self.assertAlmostEqual(result['action_tv95'][1], .496)


if __name__ == '__main__':
    unittest.main()
