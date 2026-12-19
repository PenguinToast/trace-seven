"""Fixed-state exploration measurements keep seat, legality and timing distinct."""
import unittest

import numpy as np

from tail_census import CONTINUE, measure


class Census(unittest.TestCase):
    def test_reordering_proportions_and_forced_rows(self):
        # One forced Continue, two equally scored actions, then a dominant
        # Runner option with a scarce Continue and a scarce non-pass.
        keys = np.array([[3, 1, 6, 0, 1], [1, 0, 2, 0, 2], [5, 1, 6, 0, 3]])
        scores = np.array([1., 0., 0., 2., -10., -10.], dtype='f')
        kinds = np.array([CONTINUE, 1, 2, 8, CONTINUE, 7])
        report = measure(keys, scores, kinds, chunk=1)
        self.assertEqual(report, measure(keys, scores, kinds))
        self.assertEqual(report['corp']['all']['touched'], 0)
        r = report['runner']
        self.assertEqual(r['all'], r['phases']['response'])
        self.assertEqual(r['all'], r['by_continue']['present'])
        stats = r['all']
        self.assertEqual(stats['rows'], 1)
        self.assertEqual(stats['certain'], 1)
        self.assertGreater(stats['tv'], 0)
        self.assertAlmostEqual(stats['tv'], 2 * stats['to_continue'])
        self.assertAlmostEqual(stats['tv'], stats['new_mass']-stats['old_mass'])
        perm = [0, 1, 2, 4, 5, 3]
        other = measure(keys, scores[perm], kinds[perm])
        self.assertAlmostEqual(stats['tv'], other['runner']['all']['tv'])
        with self.assertRaises(ValueError):
            measure(keys, scores[:-1], kinds[:-1])


if __name__ == '__main__':
    unittest.main()
