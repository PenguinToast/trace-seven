"""Local score and off-trajectory invariants for E510."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from update_alignment import score, split
from update_transfer import tangent


class UpdateTransferTest(unittest.TestCase):
    def test_tangent_is_invariant_to_padding_constant_and_slot_permutation(self):
        x = np.array([[[1., 2., -np.inf]], [[2., -3., -np.inf]], [[0., 1., -np.inf]]])
        y = tangent(x, [2], [1])
        np.testing.assert_allclose(tangent(x[:, :, [1, 0, 2]], [2], [0]), y, atol=1e-14)
        p = 1/(1 + np.exp(-1.))
        self.assertAlmostEqual(y[0, 0], p)
        self.assertAlmostEqual(y[0, 1], -6*(1-p))
        self.assertAlmostEqual(y[0, 3], 36*p*(1-p))
        # Third model only shifted both logits by a constant.
        np.testing.assert_allclose(y[0, [2, 4, 5, 7]], 0., atol=1e-14)
        self.assertGreater(y[0, 6], 0.)
        with self.assertRaises(ValueError):
            tangent(x, [2], [2])
        with self.assertRaises(ValueError):
            tangent(x, [1], [0])

    def test_terminal_is_seat_relative_and_forced_rows_never_consume_credit(self):
        # Runner has two decisions. First has derivative +1, second zero.
        rows = np.zeros((4, 14))
        rows[:, 1] = [1, 0, 1, 1]
        rows[:, 2] = [2, 2, 1, 3]
        rows[:, 3] = [2, 6, 2, 6]
        rows[:, 4] = [-1, 1, -1, -1]
        rows[:, 5] = [.2, .3, .75, .1]
        rows[:, 7] = [1., 12., 13., 0.]
        a = score(rows, 1)
        self.assertEqual(a[0], 2)
        self.assertAlmostEqual(a[6], -.1-.8*1.1, places=6)
        self.assertAlmostEqual(a[8], .847*(-.1-.865*1.1), places=6)
        self.assertAlmostEqual(a[10], .847*(-.1-.6*1.1), places=6)
        self.assertAlmostEqual(a[12], -1.2)
        # Credit crosses the action-to-response boundary before partitioning.
        total, action, response, other = split(rows, 1)
        np.testing.assert_allclose(total, a)
        np.testing.assert_allclose(action + response + other, a)
        self.assertEqual((action[0], response[0], other[0]), (1, 1, 0))
        self.assertEqual(action[6], a[6])
        rows[:, 6] = [.95, .97, .99, .96]
        bands = split(rows, 1, probability=True)
        np.testing.assert_allclose(bands[4], action)
        np.testing.assert_allclose(bands[7], response)
        np.testing.assert_allclose(bands[[5, 6]], 0)
        rows[1, 2] = 1
        b = score(rows, 1)
        self.assertAlmostEqual(b[10], .847*(-.1-.9*1.1), places=6)
        self.assertEqual(a[6], b[6])
        self.assertEqual(a[8], b[8])


if __name__ == '__main__':
    unittest.main()
