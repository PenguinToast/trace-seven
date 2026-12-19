"""Opening analysis must never confuse the seats, use labels or fit on test data."""
import unittest
import numpy as np

import opening_values as opening


class Opening(unittest.TestCase):
    def test_input_and_tail_are_unlabelled(self):
        a = np.zeros(4+48+33*3+2*36, dtype='<i2')
        a[:5] = [3, 2, -1, 0, 0]
        a[-3:] = -1
        b = a.copy()
        b[4] = 1
        def parse(*rows):
            return list(opening.packed_rows(np.concatenate(rows).tobytes(), 1))
        self.assertEqual(len(parse(a, b)), 2)
        for rows in [(b, a), (a, a), (a, b[:-1]), (a, b, a)]:
            with self.assertRaises(ValueError):
                parse(*rows)
        for idx, replacement in [(2, 0), (3, 1), (-1, 1)]:
            changed = b.copy()
            changed[idx] = replacement
            with self.assertRaises(ValueError):
                parse(a, changed)

    def test_calibration_uses_training_rows_and_selected_columns(self):
        fit = np.array([[.25, -1], [.25, 1], [-.25, -1], [-.25, 1]])
        truth = np.array([1, 1, -1, -1])
        query = np.array([[1., -1], [-1., 1], [.125, 1]])
        result, beta = opening.calibration(fit, query, [0], truth)
        np.testing.assert_allclose(beta, [0., 4.], atol=1e-12)
        np.testing.assert_allclose(result, [1., -1., .5])
        result, _ = opening.calibration(fit, query, [1], truth)
        np.testing.assert_allclose(result, 0., atol=1e-12)
        with self.assertRaises(ValueError):
            opening.calibration(fit, query, [0], np.array([1, 0, -1, -1]))


if __name__ == '__main__':
    unittest.main()
