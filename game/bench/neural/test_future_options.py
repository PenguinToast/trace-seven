"""Mechanics of the held-registration option forecast and direction comparison."""
import unittest

import numpy as np

from future_options import KINDS, WIDTH, projection, targets, unit


class FutureOptionTests(unittest.TestCase):
    def test_changes_at_later_choices_exclude_the_immediate_menu_and_last_four_rows(self):
        menus = np.eye(KINDS)[[1, 2, 3, 3, 3, 4]]
        count = np.array([2, 4, 8, 8, 8, 4])
        out = targets(menus, count)
        np.testing.assert_array_equal(out[:, 0], [1, 1, 0, 0, 0, 0])
        np.testing.assert_allclose(out[0, 1+WIDTH:1+WIDTH+KINDS], menus[1]-menus[0])
        np.testing.assert_allclose(out[0, 1+3*WIDTH:1+3*WIDTH+KINDS], menus[2]-menus[0])
        self.assertAlmostEqual(out[0, -1], np.log(4))
        self.assertAlmostEqual(out[0, 1+2*WIDTH+2], 1/(1+.8+.64+.512))
        np.testing.assert_array_equal(out[2:, 1+WIDTH:], 0.)
        self.assertFalse(targets(menus[:1], count[:1])[:, 0].any())

    def test_axis_selection_in_input_space_and_equal_draw_scale(self):
        w = np.array([[3., 0.], [4., 0.], [0., 1.]])
        p = projection(w, 1)
        np.testing.assert_allclose(p@w, [[3., 0.], [4., 0.], [0., 0.]])
        draws = np.array([[2., -3., 0.], [5., 3., 1.]])
        v = unit(p@np.ones(3), draws)
        self.assertAlmostEqual(np.mean((draws@v)**2), 1.)
        with self.assertRaisesRegex(ValueError, 'Insufficient'):
            projection(np.zeros_like(w), 1)
