"""E1057. Paired seats and controls, crossed family draws and schedule effects."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_strength as study


def grid(n):
    # Two published title sets for the first Corp identity.
    return [((c, r), ((max(c, 1), r), (c, r))) for c in range(n) for r in range(n)]


class StrengthTest(unittest.TestCase):
    def test_shared_hard_slots_and_both_learners_stay_paired(self):
        keys = grid(6)
        table = np.zeros((4, 2, len(keys), 2, 4), dtype=np.int32)
        # Both lanes share one Hard outcome on a deal, even when the
        # two independent chance streams have opposite outcomes.
        table[:2, :, :, 1, :] = 1
        table[0, 1, :, 0, 1] = 1
        table[1, 1, :, 0, 2] = 1
        table[2, 1, :, 0, 3] = 1
        table[3, 1, :, 0, 0] = 1
        estimates = study.resample(keys, draws=100)
        weights = np.zeros((3, len(keys)))
        weights[:, :2] = [1., -1.]
        out = study.strength(table, estimates, weights)
        self.assertEqual(out['transfer']['control'], [108, 216])
        self.assertEqual(out['transfer']['wins'], [0, 108])
        self.assertEqual(out['transfer']['games'], 432)
        self.assertEqual(out['transfer']['by_grid'], [72, 36])
        self.assertEqual(out['scripted']['wins'], [0, 72])
        self.assertEqual(out['past']['by_grid'], [0, 36])
        self.assertEqual(out['hard']['by_grid'], [0, 36])
        self.assertEqual(out['transfer']['change_pp'], [25.]*3)
        self.assertEqual(out['transfer']['gap_pp'], [-25.]*3)
        self.assertEqual(out['transfer']['crossed_pp'], [25.]*3)
        table[1, 1, 2, 1, 0] = 0
        with self.assertRaisesRegex(ValueError, 'Different controls'):
            study.strength(table, estimates, weights)

    def test_whole_family_sensitivity_tracks_shared_row_effects(self):
        keys = grid(12)
        draws, crossed = study.resample(keys, draws=300)
        only_first_family = np.array([c == 0 for (c, _), _ in keys])
        self.assertGreater((crossed@only_first_family).std(), 2*(draws@only_first_family).std())
        with self.assertRaisesRegex(ValueError, 'family cross'):
            study.resample(keys[1:], draws=300)

    def test_exposure_adjustment_removes_each_lists_additive_effect(self):
        keys = grid(8)
        c, r = np.array([lists for _, (_, lists) in keys]).T
        identity, _ = np.array([ids for _, (ids, _) in keys]).T
        counts = 1 + (identity*11+r*5) % 19
        weights = study.exposure_slopes(keys, counts, draws=100)
        response = .035*np.log2(counts+1) + .01*c*c - .2*r
        np.testing.assert_allclose(weights@response, .035, atol=1e-10)
        raw = np.log2(1.+counts).reshape(8, 8)
        residual = raw-raw.mean(0)-raw.mean(1, keepdims=True)+raw.mean()
        self.assertAlmostEqual(study.residual_sd(weights), residual.std())
        with self.assertRaisesRegex(ValueError, 'confounded'):
            study.exposure_slopes(keys, identity, draws=10)

    def test_one_joint_exposure_per_training_pair_even_when_cells_repeat(self):
        reference = [dict(identity=k, cards={str(i): 3}, side='corp' if i < 2 else 'runner')
                     for i, k in enumerate(['c', 'c', 'r', 'z'])]
        keys = [(('a', 'b'), (('c', 'r'), ('d0', 'd2'))),
                (('c', 'b'), (('c', 'r'), ('d1', 'd2')))]
        counts, info = study.exposure(keys, reference, [(0, 2), (1, 2)], reference,
                                      [(0, 2), (0, 3), (1, 2)], study.support.proximity(reference, reference))
        self.assertEqual(counts.tolist(), [2, 2])
        self.assertEqual(info['possible'], 1)
        self.assertEqual(info['identity_positions'], 2)
        self.assertEqual(info['cells']['exact'], 2)


if __name__ == '__main__':
    unittest.main()
