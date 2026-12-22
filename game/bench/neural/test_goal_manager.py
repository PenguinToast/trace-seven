"""Focused checks for the treatment of a code across the turn boundary."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import goal_manager as gm


class Manager(unittest.TestCase):
    def test_redraw_enumerates_all_pairs_and_absent_second_turn_cancels(self):
        rng = np.random.default_rng(77)
        q = rng.dirichlet(np.ones(4), 2)
        a, b = rng.random((2, 2, 4))
        b[1] = 1.
        y = gm.returns(q, (None, a, b))
        joint = sum(q[:, i]*q[:, j]*a[:, i]*b[:, j] for i in range(4) for j in range(4))
        np.testing.assert_allclose(y['redraw'], joint)
        self.assertAlmostEqual(y['held'][1], y['redraw'][1])
        self.assertAlmostEqual(y['held'][1], y['first'][1])

    def test_policy_recovers_context_and_has_no_preference_on_ties(self):
        x = np.array([[-1.], [1.]]*10)
        a = np.where(x > 0, [1.3, .7, 1., 1.], [.7, 1.3, 1., 1.])
        policy, fixed = gm.fit(x, (None, a, np.ones_like(a)), np.ones(len(x)))
        np.testing.assert_equal(fixed, np.full(4, .25))
        np.testing.assert_equal(policy(x[:2]), [[.125, .625, .125, .125], [.625, .125, .125, .125]])


if __name__ == '__main__':
    unittest.main()
