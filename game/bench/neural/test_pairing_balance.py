"""Checks for held-out registration comparisons and scoring E494 winners."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pairing_balance as balance
from registration_signal import Game


class Balance(unittest.TestCase):
    def test_common_exclusion_is_symmetric_and_deck_specific(self):
        c = ('corp', ())
        r, other, third = [('runner', (('program', k),)) for k in (1, 2, 3)]
        stock = [Game(c, x, 1, i) for i, x in enumerate([r, r, r, other, third, other], 0)]
        stock[2:] = [g._replace(rotation=16) for g in stock[2:]]
        paired = [g._replace(runner=x) for g, x in zip(stock, [r, other, other, r, other, other])]
        _, masks = balance.slices(stock, paired, {(c, r)})
        self.assertEqual(np.flatnonzero(masks['moved_unseen']).tolist(), [4])
        self.assertEqual(np.flatnonzero(masks['fixed']).tolist(), [5])
        self.assertEqual(np.flatnonzero(masks['moved']).tolist(), [1, 2, 3, 4])
        paired[0] = paired[0]._replace(outcome=-1)
        with self.assertRaisesRegex(ValueError, 'opening'):
            balance.slices(stock, paired, set())

    def test_favorite_can_switch_and_rotations_resample_together(self):
        rows = [Game(('c', ()), ('r', ()), y, i) for i, y in ((1, 1), (1, -1), (2, 1), (2, -1))]
        old = balance.metrics(rows, np.array([.8, .8, 0., -.8]))
        new = balance.metrics(rows, np.array([-.8, -.8, 0., -.8]))
        np.testing.assert_array_equal(old['favorite'], [1, 0, .5, 1])
        result = balance.summarize(old, new, np.array([1, 1, 2, 2]), np.ones(4, dtype=bool))
        self.assertEqual(result['favorite']['paired95'], [0., 0.])
        self.assertEqual(result['rotations'], 2)
        self.assertAlmostEqual(result['brier']['control'], (.01+.81+.25+.01)/4)
