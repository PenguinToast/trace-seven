"""A forecast only beats its matched control by assigning switches to better roots."""
from itertools import permutations
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_permute as trial


class Placement(unittest.TestCase):
    def test_exact_permutation_and_donor_deletion(self):
        group = [(3, [1,0,1], 2), (15, [1,0,0], -2), (36, [0,1,0], 1), (68, [0,0,1], 3)]
        gaps, _, _, _ = trial.adjusted(group)
        for deleted in (None, 3, 15, 36, 68, 100):
            cases = [row for row in group if row[0] != deleted]
            switches = np.asarray([r[1] for r in cases])
            delta = np.asarray([r[2] for r in cases])
            expected = np.mean([delta @ order for order in permutations(switches)], axis=0)
            np.testing.assert_allclose(gaps[0 if deleted is None else deleted+1], delta@switches-expected,
                                       atol=1e-12)

    def test_single_direction_or_singleton_only_changes_the_mix(self):
        for n in (1, 9):
            group = [(i, [1,0,1], i%7-3) for i in range(n)]
            gaps, *_ = trial.adjusted(group)
            np.testing.assert_array_equal(gaps, np.zeros_like(gaps))
            with self.assertRaises(ValueError):
                trial.adjusted(group + [group[0]])

    def test_all_opportunities_in_denominator_and_strata_do_not_exchange(self):
        # A deterministic switch in one class has no placement benefit.
        rows = {('early','a','medium',i): None for i in range(144)}
        for i in range(4):
            rows['early','a','medium',i] = ((i < 2, True), [int(i<2)]*3, 3 if i<2 else -3)
        result = trial.analyze(rows)
        self.assertEqual((result['games'],result['roots']), (144,4))
        for row in result['horizons'].values():
            self.assertAlmostEqual(row['vs_sample_pp'], 200/144)
            self.assertEqual(row['vs_matched_pp']['mean'], 0.)
            self.assertGreater(row['vs_coarse_pp']['mean'], 0.)


if __name__ == '__main__':
    unittest.main()
