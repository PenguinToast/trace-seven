"""Keep the two policies and all opponents clustered on their physical pairing."""
import unittest
from unittest.mock import patch

import numpy as np

from turn_robust import analyze, support


class FamilyTest(unittest.TestCase):
    def test_resampling_keeps_correlated_seeds_and_full_family_effects(self):
        keys = [((f'c{i}', f'r{j}'), ()) for i in range(12) for j in range(12)]
        wins = np.zeros((144, 2, 3, 4), dtype=int)
        wins[:, 0, :, 1] = 1
        wins[:, 1, :, 2] = 1
        wins[:12, :, 2, 3] = 1
        with patch.object(support, 'GRID', support.digest(sorted(keys))):
            result = analyze(keys, wins)
            revised = result['all']['revised']
            self.assertEqual(revised['by_grid_pp'], [-100., 100.])
            self.assertEqual(revised['crossed95_pp'], [0., 0.])
            ranking = result['hard']['ranking']
            self.assertEqual(ranking['leave_one_family_pp']['c0'], 50.)
            self.assertAlmostEqual(ranking['pp'], 50-100/12)
            with self.assertRaisesRegex(ValueError, 'Incomplete'):
                analyze(keys, wins[:, :1])
