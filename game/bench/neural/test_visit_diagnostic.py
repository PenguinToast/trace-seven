"""The proposed occupancy correction uses only earlier moves of one seat."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_seat_shift import row
import visit_diagnostic as visit


class VisitTest(unittest.TestCase):
    def test_exclusive_products_reset_before_the_short_tail(self):
        x = np.log([2., 3., .25, .4, 1.2, 1.1, .7])
        np.testing.assert_allclose(visit.earlier(x, 3), [1., 2., 6., 1., .4, .48, 1.])
        np.testing.assert_array_equal(visit.earlier(x, 1), np.ones(len(x)))
        with self.assertRaises(ValueError):
            visit.earlier(x, 0)

    def test_forced_rows_use_slots_but_opponent_rows_never_enter_the_block(self):
        # A 3x likelihood ratio at row 0 applies to row 15, capped at 2.
        # Row 16 begins a fresh block. GAE still spans all three choices.
        first = row(0, [.25, .75], [.75, .25])
        forced = row(0, [1.], [1.])
        other = row(1, [.5, .5], [.05, .95])
        last = row(0, [.5, .5], [.7, .3])
        rows = np.array([first, other] + [forced]*14 + [last, last])
        result = visit.game(rows, 0)
        base, main = result[:2]
        np.testing.assert_array_equal(main[[visit.N, visit.OBS, visit.BLOCKS, visit.CAPPED]], [3, 17, 2, 1])
        np.testing.assert_allclose(main[[visit.WEIGHT, visit.SQUARE]], [4., 6.])
        self.assertAlmostEqual(main[visit.KL], first[-1]+2*last[-1])
        self.assertEqual(main[visit.KL], base[visit.KL])
        credit = visit.score.advantage(np.full(3, .4), 1.)
        self.assertAlmostEqual(main[visit.CLIPPED]-base[visit.CLIPPED], .2*credit[1])
        self.assertAlmostEqual(main[visit.RAW]-base[visit.RAW], .4*credit[1])
        # The fitted child's direction can change independently of its sibling.
        rows[:, [7, 9, 11, 12]] = 0.
        np.testing.assert_array_equal(visit.game(rows, 0), result)

    def test_neutral_sibling_preserves_every_term_and_invalid_forced_ratio_fails(self):
        choice = row(1, [.6, .4], [.6, .4])
        rows = np.array([choice, row(1, [1.], [1.]), choice])
        result = visit.game(rows, 1)
        np.testing.assert_array_equal(result[:, visit.SHIFT:], 0.)
        rows[1, visit.OTHER] = .1
        with self.assertRaises(ValueError):
            visit.game(rows, 1)


if __name__ == '__main__':
    unittest.main()
