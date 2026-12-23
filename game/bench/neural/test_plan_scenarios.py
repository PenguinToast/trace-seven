"""Tests for comparing the same choices in different hidden scenarios."""
import numpy as np
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_scenarios as s


class Scenarios(unittest.TestCase):
    def test_remove_world_and_opening_shifts(self):
        table = np.zeros((1, 2, 8, 4))
        table[:, 1] = .3
        table[:, :, 7] += .1
        table[..., 2] -= .5
        x = s.components(table.reshape(1, 16, 4))
        for k in ('opening', 'follow', 'common'):
            total, shared = s.moments(x[k])
            np.testing.assert_allclose(total, shared)
            self.assertGreater(shared[0], 0)
        np.testing.assert_allclose(s.moments(x['interaction']), 0, atol=1e-12)
        np.testing.assert_allclose(s.predictions(x['opening']), 15.)
        np.testing.assert_allclose(s.predictions(x['follow']), 5.)

    def test_fit_cannot_see_opposite_world(self):
        x = np.array([[[[0., 0., 0., 0.], [1., 1., -1., -1.]]]])
        np.testing.assert_allclose(s.predictions(x), [[.5, -1/6, 1/6, -1/6, 1/6, -.5]])
        total, shared = s.moments(x)
        np.testing.assert_allclose(shared/total, -1/3)

    def test_opposite_suffix_preferences_cancel_only_in_shared_component(self):
        table = np.zeros((1, 16, 4))
        table[:, 3] = .5
        table[:, 11] = -.5
        x = s.components(table)
        np.testing.assert_allclose(s.moments(x['common']), 0.)
        np.testing.assert_allclose(s.moments(x['interaction']), s.moments(x['follow']))


if __name__ == '__main__':
    unittest.main()
