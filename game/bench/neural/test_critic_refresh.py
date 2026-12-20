"""Exercise temporal isolation and scoring without requiring archived games."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from critic_refresh import Tape, check_pair, predict, refresh, report, sample, score, targets


class CriticRefresh(unittest.TestCase):
    def test_only_adjacent_disjoint_rotations_from_one_learner(self):
        old = Tape('a', 20, 'old', frozenset(['x', 'y']))
        new = Tape('a', 21, 'fresh', frozenset(['z']))
        check_pair(old, new)
        for bad in [replace(new, arm='b'), replace(new, rotation=22), replace(new, seed='old'),
                    replace(new, hashes=frozenset(['x', 'z']))]:
            with self.assertRaises(ValueError):
                check_pair(old, bad)
        with self.assertRaises(ValueError):
            check_pair(new, old)
        self.assertEqual(len(set(np.concatenate([sample('b', i) for i in range(20, 24)]))), 4*54)

    def test_credit_stays_within_game_and_seat_and_skips_forced_ticks(self):
        game = np.array([0, 1, 0, 0, 1, 0])
        seat = np.array([0, 0, 1, 0, 0, 0])
        count = np.array([2, 2, 2, 1, 3, 2])
        value = np.array([0., .4, .6, -.8, .3, .2])
        outcome = np.array([1, -1, -1, 1, -1, 1])
        np.testing.assert_allclose(targets(game, seat, count, value, outcome), [.96, -.935, -1, .96, -1, 1])

    def test_refresh_never_mutates_archived_head_or_trains_unbalanced_surplus(self):
        head = torch.nn.Linear(2, 2, bias=False)
        torch.nn.init.zeros_(head.weight)
        rows = dict(context=np.ones((9, 2), np.float32), side=np.array([0]*7+[1]*2, dtype=np.int64),
                    target=np.array([1]*7+[-1]*2, np.float32))
        fitted, n = refresh(head, rows)
        self.assertEqual(n, 2)
        self.assertTrue(head.weight.requires_grad)
        self.assertIsNone(head.weight.grad)
        self.assertFalse(fitted.weight.requires_grad)
        np.testing.assert_array_equal(predict(head, rows), 0)
        self.assertTrue((predict(fitted, rows) * rows['target'] > 0).all())

    def test_fixed_forecast_bins_and_game_clusters_on_reused_deal_indices(self):
        head = torch.nn.Identity()
        rows = dict(game=np.array([0, 0, 1, 1]), count=np.array([3, 2, 2, 1]),
                    outcome=np.array([1, 1, -1, 1]), side=np.array([0, 0, 1, 0], dtype=np.int64),
                    target=np.array([.6, 1., -1., 1.]), value=np.zeros(4),
                    context=np.array([[1., 0.], [1., 0.], [0., -1.], [-1., 0.]]))
        first = score(rows, head)
        result = report([first, first])
        corp = result['corp']['total']
        self.assertEqual((corp['games'], corp['choices']), (2, 4))
        self.assertEqual(result['runner']['total']['choices'], 2)
        self.assertEqual(corp['paired95'], [-.25, -.25])
        self.assertEqual([r['choices'] for r in result['corp']['win_bins']], [0, 0, 4, 0, 0])


if __name__ == '__main__':
    unittest.main()
