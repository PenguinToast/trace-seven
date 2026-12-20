"""Binary actor estimators on separate continuation draws."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import branch_credit as fork
import binary_baseline as baseline


class BranchCreditTest(unittest.TestCase):
    def test_delayed_bootstrap_and_censored_terminal(self):
        self.assertEqual(fork.targets([], -1), (-1, -1))
        np.testing.assert_allclose(fork.targets([.3], 1), [.86, 1])
        np.testing.assert_allclose(fork.targets([.3, -.5], 1), [.62, .7])
        # The terminal label cannot fill an unobserved forecast after the cap.
        np.testing.assert_allclose(fork.targets([.2]*32, -1), [.2, .2])
        self.assertEqual(fork.targets([.4]*32, -1), fork.targets([.4]*32, 1))

    def test_excess_integrates_current_action_and_uses_the_other_outcome(self):
        p = np.array([.75])
        a = np.array([[[.7, -.4], [.6, 1.1]]])
        z = np.array([[[1., -1.], [-1., 1.]]])
        stats = fork.parts(p, a, z)
        risk = 0.
        for draw in (0, 1):
            opposite = z[0, 1-draw]
            truth = .75*.25*(opposite[1]-opposite[0])
            for j, prob in enumerate((.25, .75)):
                actual = (j-.75)*a[0, draw, j]
                risk += .5*prob*((actual-truth)**2-truth**2)
        self.assertAlmostEqual(stats['excess'][0], risk)
        other = fork.parts(1-p, a[:, :, ::-1], z[:, :, ::-1])
        for key in stats:
            np.testing.assert_allclose(other[key], stats[key])

    def test_fixed_correction_removes_only_the_sampling_term(self):
        p = np.array([.75])
        a = np.array([[[.5, -.1], [.5, -.1]]])
        z = np.array([[[1., -1.], [-1., -1.]]])
        optimum = .75*.5 + .25*(-.1)
        base, corrected = (fork.parts(p, a-b, z) for b in (0., optimum))
        self.assertAlmostEqual(corrected['sampling'][0], 0.)
        self.assertAlmostEqual(base['sampling'][0], base['persistent'][0])
        self.assertAlmostEqual((base['excess']-corrected['excess'])[0], base['persistent'][0])
        self.assertAlmostEqual(base['repeat'][0], corrected['repeat'][0])

    def test_baseline_is_the_same_for_either_binary_action(self):
        p = np.array([.125, .75, .375])
        v = np.array([.1, -.8, .9])
        coeff = np.random.default_rng(746).normal(0, .1, (12, 3))
        coeff[:, 0] = 0.
        a, b = (baseline.adjusted(v, prob, coeff) for prob in (p, 1-p))
        np.testing.assert_array_equal(a, b)
        np.testing.assert_array_equal(a[:, 0], 0.)
        self.assertTrue((np.abs(v[:, None]+a) <= 1).all())


if __name__ == '__main__':
    unittest.main()
