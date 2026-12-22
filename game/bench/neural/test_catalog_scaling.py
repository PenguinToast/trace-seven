"""Pair learning comparisons on the original matchup and the learner."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_scaling_score as score


def fixture():
    games = [dict(deal=i, winner='corp', steps=2, passes=1, digest='a'*64) for i in range(24)]
    return {k: {a: {arm: deepcopy(games) for arm in (*score.duel.SIDES, 'mirror')}
                for a in score.AGES} for k in score.ORIGINS}


class Scale(unittest.TestCase):
    def test_keep_draws_of_one_deck_together(self):
        rows = fixture()
        for k in score.ORIGINS:
            rows[k]['traverse']['runner'][8]['winner'] = 'runner'
        stats = score.summarize(score.wins(rows, 'runner'))
        self.assertEqual(stats['all']['n'], 96)
        self.assertEqual(stats['expanded']['hard_early_late'], [0, 0, 4])
        self.assertEqual(stats['expanded']['net_by_learner'], [1]*4)
        self.assertEqual(stats['standard']['growth_pp'], [0., 0., 0.])
        self.assertEqual(stats['historical']['growth_pp'][0], 12.5)
        self.assertEqual(stats['historical']['growth_pp'][1], 0.)
        for name, ids in score.draws().items():
            self.assertTrue(np.all(np.array(score.duel.GROUPS)[ids] == name))

    def test_require_identical_mirror_and_all_lanes(self):
        rows = fixture()
        rows['b0']['reach']['mirror'][10]['winner'] = 'runner'
        with self.assertRaisesRegex(ValueError, 'Different control'):
            score.wins(rows, 'corp')
        del rows['b0']
        with self.assertRaisesRegex(ValueError, 'Wrong cohort'):
            score.wins(rows, 'corp')
