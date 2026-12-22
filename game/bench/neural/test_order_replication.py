"""Cross-study uncertainty must preserve whole families and repeated deals."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import order_replication as study


class OrderReplication(unittest.TestCase):
    def test_resort_and_reject_family_substitutions(self):
        def grid(names, data):
            return dict(families=names, scores={1: {key: data for key in study.NAMES}})
        left = grid(['a', 'b'], [1, 2])
        right = grid(['b', 'a'], [2, 1])
        a, b = study.crossover([left, right], 1, ['a', 'b'])
        np.testing.assert_array_equal(a, b)
        for labels in (['a', 'a'], ['a', 'c']):
            with self.assertRaises(ValueError):
                study.crossover([left, grid(labels, [1, 2])], 1, ['a', 'b'])

    def test_omissions_and_conditional_resampling(self):
        sample = study.weights()
        np.testing.assert_allclose(sample.sum(1), 1.)
        # Only the first Corp family changes, across all Runner families.
        rows = np.zeros((2, 144))
        rows[:, :12] = 3
        r = study.effect(rows, 3, sample)
        self.assertAlmostEqual(r['pp'], 100/12)
        np.testing.assert_allclose(r['omit']['corp'], [0., 100/11])
        np.testing.assert_allclose(r['omit']['runner'], [100/12]*2)
        self.assertEqual(r['crossed95'][0], 0.)
        self.assertGreater(r['crossed95'][1], r['pp'])
        r = study.effect(np.vstack((rows, -rows)), 3, sample)
        self.assertEqual(r['crossed95'], [0., 0.])


if __name__ == '__main__':
    unittest.main()
