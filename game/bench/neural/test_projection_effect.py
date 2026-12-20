"""Check the two substitution orders on distributions with a known interaction."""
import sys
from pathlib import Path
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from projection_effect import decompose, summary


class ProjectionEffectTests(unittest.TestCase):
    def test_interaction_is_split_and_effects_can_cancel(self):
        def menu(p):
            return np.array([[p, 1-p, 0.]])

        # The two substitutions change P(first) by +.1 and +.5.
        # In isolation the rest of the model moves in the opposite direction.
        row, = decompose(menu(.4), menu(.5), menu(.1), menu(.6), menu(.25))
        # The two nonzero options contribute equally to each dot product.
        np.testing.assert_allclose(row, [.2, .3, .1, .15, .12, .08, 1, 1])
        report = summary(np.tile(np.r_[1, row], (12, 1)))
        self.assertAlmostEqual(report['aligned_share'], 1.5)
        self.assertEqual(report['projection_switches'], 12)

    def test_constant_head_has_no_effect_even_if_the_body_changes(self):
        a = np.array([[.85, .15], [.25, .75]])
        b = a[:, ::-1]
        rows = decompose(a, a, b, b, a)
        np.testing.assert_array_equal(rows[:, [1, 3, 4, 7]], np.zeros((2, 4)))
        np.testing.assert_array_equal(rows[:, 0], rows[:, 2])


if __name__ == '__main__':
    unittest.main()
