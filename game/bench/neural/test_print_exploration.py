"""Exact small-menu checks for the E700 frozen-path comparison."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from print_exploration import measure, np


class PrintExploration(unittest.TestCase):
    def test_consistent_offsets_concentrate_exposure_at_equal_kl(self):
        # Duplicate plays of a title together have mass .5. At log(3) they
        # have .75 or .25 against a neutral anonymous option. Adjacent signs
        # enumerate all four possible independent two-menu assignments.
        signs = np.array([[0., s] for s in (1, 1, -1, -1)])
        menu = np.array([1, 1, 0]), np.array([4, 4, 1]), np.array([.1, .4, .5]), True
        kl, main_kl, result = measure([menu, menu], signs, np.log(3.))
        self.assertAlmostEqual(kl, np.log(4./3))
        self.assertAlmostEqual(main_kl, kl)
        count, shared, independent = result[1]
        self.assertEqual(count, 2)
        np.testing.assert_allclose(shared, [1., .6875, .3125])
        np.testing.assert_allclose(independent, [1., .75, .25])

    def test_non_play_actions_share_offset_but_never_count_as_plays(self):
        signs = np.array([[0., 1.]])
        menu = np.array([1, 1]), np.array([4, 8]), np.array([.3, .7]), True
        reaction = np.array([0, 1]), np.array([1, 8]), np.array([.5, .5]), False
        kl, main_kl, result = measure([menu, reaction], signs, 1.)
        self.assertAlmostEqual(main_kl, 0.)
        self.assertGreater(kl, 0.)
        count, shared, independent = result[1]
        self.assertEqual(count, 1)
        np.testing.assert_allclose(shared, [.3, .3, 0.], atol=1e-12)
        np.testing.assert_array_equal(shared, independent)


if __name__ == '__main__':
    unittest.main()
