"""Direction and magnitude answer distinct questions on a fixed trajectory."""
import unittest

import numpy as np

from movement_report import summary, totals


class SharedMovement(unittest.TestCase):
    def setUp(self):
        self.keys = np.array([[0, 0, 2], [0, 1, 2], [2, 0, 3], [2, 1, 2]])
        # A third action has zero probability but remains legal.
        self.base = np.tile([.5, .5, .3, .7, .5, .5, 0, .3, .7], (4, 1))
        self.shift = np.array([-.25, .25, 0, 0, -.25, .25, 0, 0, 0])

    def test_disagreement_can_increase_despite_shared_direction(self):
        end = self.base + np.array([self.shift, self.shift/2]*2)
        result = summary([totals(self.keys, self.base, end, 0)], draws=20)
        self.assertEqual(result['menus'], 2)
        base = result['groups']['base']
        np.testing.assert_allclose(base['cosine'], 1)
        np.testing.assert_allclose(base['switch'], 100)
        np.testing.assert_allclose(base['step'], 18.75)
        np.testing.assert_allclose(base['gap_change'], 12.5)

    def test_opposing_origins_move_same_distance_in_opposite_directions(self):
        end = self.base + np.array([self.shift, -self.shift]*2)
        table = totals(self.keys, self.base, end, 0)
        result = summary([table, table], draws=20)
        self.assertEqual((result['games'], result['menus']), (4, 4))
        np.testing.assert_allclose(result['groups']['across']['cosine'], -1)
        np.testing.assert_allclose(result['groups']['within']['cosine'], 1)
        np.testing.assert_allclose(result['groups']['fast']['switch'], 50)
        np.testing.assert_allclose(result['groups']['fast']['step'], 25)
        # The Runner row is unchanged. A direction without movement is undefined.
        with self.assertRaisesRegex(ValueError, 'No movement'):
            summary([totals(self.keys, self.base, end, 1)], draws=20)

    def test_reversal_counts_only_retraced_probability_mass(self):
        mid = self.base + self.shift
        for distance, undone, returned in ((1.5, 0, 0), (.25, 75, 0), (-.25, 100, 100)):
            with self.subTest(distance=distance):
                end = self.base + distance*self.shift
                table = totals(self.keys, self.base, end, 0, mid=mid)
                base = summary([table], draws=20)['groups']['base']
                np.testing.assert_allclose(base['reversed_pct'], undone)
                np.testing.assert_allclose(base['returned'], returned)

    def test_convergence_can_mask_a_shared_change_orthogonal_to_the_old_gap(self):
        keys = np.array([[0, 0, 3], [1, 0, 3]])
        start = np.array([[.625, .125, .25], [.125, .625, .25]]*2)
        end = np.tile([.3125, .3125, .375], (4, 1))
        table = totals(keys, np.tile(start, 2), np.tile(end, 2), 0)
        across = summary([table], draws=20)['groups']['across']
        self.assertLess(across['cosine'][0], 0)
        np.testing.assert_allclose(across['gap_projection_pct'], 100)
        np.testing.assert_allclose(across['residual_cosine'], 1)
        np.testing.assert_allclose(across['after'], 0)


if __name__ == '__main__':
    unittest.main()
