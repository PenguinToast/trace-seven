"""Validate E1295 label timing, registration exclusions and matched support."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import delayed_fit as fit


class DelayedEffects(unittest.TestCase):
    def test_encoded_changes_cancel_the_shared_root_and_reverse_with_the_arms(self):
        levels = np.zeros((3, 4, 2, 3, 14), np.int16)
        levels[:, :, 0, :, 0] = [8, 11, 8]
        levels[:, :, 1, :, 0] = [1, 3, 1]
        seen = np.ones(levels.shape[:-1], bool)
        covered, first, later = fit.contrasts(levels, seen)
        self.assertTrue(covered.all())
        np.testing.assert_allclose(first[..., 0], np.arcsinh(8.)-np.arcsinh(1.))
        np.testing.assert_allclose(later[..., 0, 0], np.arcsinh(11.)-np.arcsinh(3.)-first[..., 0])
        self.assertFalse(later[..., 1, :].any())
        _, reverse, delayed = fit.contrasts(levels[:, :, ::-1], seen)
        np.testing.assert_array_equal(reverse, -first)
        np.testing.assert_array_equal(delayed, -later)
        seen[0, 0, 0, 2] = False
        with self.assertRaisesRegex(ValueError, 'observation'):
            fit.contrasts(levels, seen)
        levels[0, 0, 0, 2] = 0
        covered, _, later = fit.contrasts(levels, seen)
        self.assertFalse(covered[0, 0, 2])
        self.assertFalse(later[0, 0, 1].any())

    def test_adjustment_fits_only_the_original_training_draw(self):
        train = np.arange(7) % 3 != 0
        immediate = np.ones((3, 7, 2))
        later = 3*immediate
        later[:, ~train] += 13
        later[1:] += 5
        residual = fit.adjust(immediate, later, train)
        np.testing.assert_allclose(residual[0, train], 0., atol=1e-12)
        np.testing.assert_allclose(residual[1:, train], 5.)
        np.testing.assert_allclose(residual[0, ~train], 13.)
        np.testing.assert_allclose(residual[1:, ~train], 18.)

    def cohort(self):
        ids = np.tile(np.arange(430), 4)
        slots = np.repeat(np.arange(4), 430)
        held = np.flatnonzero(ids % 3 == 0)
        train = np.flatnonzero(ids % 3 != 0)
        active = np.ones(len(ids), bool)
        active[held[-19:]] = False
        active[train[-26:]] = False
        kinds = np.repeat(active[:, None].astype(np.int16), 2, axis=1)
        x = np.zeros((len(ids), 192))
        x[active, 0] = 1-2*(ids[active] % 2)
        levels = np.zeros((3, len(ids), 2, 3, 14), np.int16)
        # Same opening kind, only a frozen feature predicts first-turn change.
        levels[:, x[:, 0] == 1, 0, 1, 0] = 1
        levels[:, x[:, 0] == -1, 1, 1, 0] = 1
        seen = np.broadcast_to(active[None, :, None, None], levels.shape[:-1]).copy()
        seen[0, held[0], 0, 1:] = False
        seen[1, held[1], 1, 2] = False
        seen[2, held[2], 1, 1:] = False
        seen[1, train[0], 0, 1:] = False
        seen[0, train[1], 0, 2] = False
        levels[~seen] = 0
        terminal = active[None, :, None, None] & ~seen
        wins = np.zeros(seen.shape[:-1], np.int8)
        wins[1, held[1], 1] = 1
        return ids, slots, active, kinds, x, levels, seen, terminal, wins

    def test_three_draw_support_terminal_incidence_and_paired_horizons(self):
        result = fit.summarize(*self.cohort())
        one, two = result['one'], result['two']
        self.assertEqual([one['fit'], two['fit']], [1118, 1117])
        self.assertEqual(one['paired_by_draw'], [556, 557, 556])
        self.assertEqual([one['delayed']['n'], two['delayed']['n']], [555, 554])
        self.assertEqual(one['terminal']['n'], 557)
        self.assertEqual(two['ended_by_draw'], [[1, 0], [0, 1], [0, 1]])
        self.assertEqual(two['ended_runner_wins_by_draw'], [[0, 0], [0, 1], [0, 0]])
        self.assertGreater(one['delayed']['new']['gain']['interval95'][0], .75)
        self.assertEqual(two['delayed']['new']['gain']['mean'], 0.)
        self.assertEqual(result['common']['n'], 554)
        self.assertLess(result['common']['adjusted']['two_minus_one']['interval95'][1], -.75)

    def test_reject_reordered_pairs_and_missing_status(self):
        args = self.cohort()
        args[0][:2] = [1, 0]
        with self.assertRaisesRegex(ValueError, 'cohort'):
            fit.summarize(*args)
        args[0][:2] = [0, 1]
        args[-2][0, 0, 0, 1] = False
        with self.assertRaisesRegex(ValueError, 'cohort'):
            fit.summarize(*args)


if __name__ == '__main__':
    unittest.main()
