"""Keep changes in the late-only panel out of the estimated learning gain."""
import unittest

import numpy as np

import summit_repeat as study


class SummitRepeat(unittest.TestCase):
    def test_only_two_matched_comparisons_contribute_to_growth(self):
        field = np.zeros((144, 4, 3, 5), dtype=np.int8)
        field[..., 1] = 1
        first = study.matched(field)
        field[..., 4] = 1
        later = study.matched(field)
        np.testing.assert_array_equal(first['growth'], .5)
        np.testing.assert_array_equal(later['growth'], first['growth'])
        np.testing.assert_allclose(later['summit']-first['summit'], 1/3)
        np.testing.assert_array_equal(later['trend_minus_parts'], 1)
        field[..., 2] = 1
        np.testing.assert_array_equal(study.matched(field)['growth'], 0)

    def test_no_partial_panel_or_missing_result(self):
        field = np.zeros((144, 4, 3, 5), dtype=np.int8)
        with self.assertRaises(ValueError):
            study.matched(field[:, :, :, :4])
        field[-1, -1, -1, -1] = -1
        with self.assertRaises(ValueError):
            study.matched(field)


if __name__ == '__main__':
    unittest.main()
