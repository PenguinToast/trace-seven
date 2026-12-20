"""Invariants for the E731 pre-action variance experiment."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import game_baseline as study


class Baseline(unittest.TestCase):
    def test_correction_uses_only_this_seat_through_its_current_prompt(self):
        v = np.linspace(-.85, .85, 22)
        m = np.tile([3, 2], len(v)//2)
        phi = study.features(v, m)
        for stop in (1, 2, 4, 5, 18):
            np.testing.assert_array_equal(phi[:stop], study.features(v[:stop], m[:stop]))
        self.assertEqual(phi[0, 2], 0.)
        self.assertEqual(phi[0, 3], 0.)
        with self.assertRaises(ValueError):
            study.features(v, m-1)

    def test_fit_keeps_cross_time_terms_within_game_only(self):
        rng = np.random.default_rng(431)
        samples = [(rng.normal(size=(15, len(study.NAMES))), rng.normal(size=15), rng.normal(size=(15, 5)))
                   for _ in range(12)]
        # Direct vector least squares, stacking all coordinates of every game.
        design = np.vstack([x.T @ phi for phi, _, x in samples])
        target = np.concatenate([x.T @ a for _, a, x in samples])
        expected = np.linalg.lstsq(design, target, rcond=None)[0]
        np.testing.assert_allclose(study.fit(samples, True, 0.), expected, atol=1e-12)
        self.assertFalse(np.allclose(study.fit(samples, False, 0.), expected))

    def test_registration_split_and_effective_variance(self):
        with self.assertRaisesRegex(ValueError, 'Overlapping'):
            study.vector_check([{0: None}, {0: None}])
        source = np.ones((4, 6, 4, 4))
        for i in range(4):
            source[i, :, 1] = (100*i + np.arange(6)[:, None])*[1., 1., 1., .5]
        report = study.summarize(source, 50)
        np.testing.assert_allclose(report['methods']['game']['variance_pct'], [-75.]*3)


if __name__ == '__main__':
    unittest.main()
