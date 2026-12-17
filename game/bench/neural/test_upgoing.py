"""Upgoing targets cut before a downhill action, independently for each seat."""
from types import SimpleNamespace
import unittest
import numpy as np

from upgoing import returns, measure


class UpgoingTests(unittest.TestCase):
    def test_use_next_one_step_estimate_to_cut_before_a_drop(self):
        # Going 0 -> .5 -> .75 -> 0, the first two actions bootstrap at
        # .75 despite the final win. The third still inherits the win.
        adv, spans = returns([0., .5, .75, 0.], 1)
        np.testing.assert_array_equal(adv, [.75, .25, .25, 1.])
        np.testing.assert_array_equal(spans, [2, 1, 2, 1])
        adv, spans = returns([0., 0., 0.], -1)
        np.testing.assert_array_equal(adv, [0., 0., -1.])
        np.testing.assert_array_equal(spans, [2, 1, 1])
        with self.assertRaises(ValueError):
            returns([0., np.nan], 1)

    def test_program_play_needs_a_new_rig_copy_when_the_basic_run_starts(self):
        def row(kind, zone, phase=2):
            x = np.zeros(52+32+72+1, dtype=np.int16)
            x[:8] = [1, 2, 1, 0, 1, 1, 3, phase]
            x[52:54] = [11, zone]
            x[120:122] = [11, kind]  # selected action 1, not the first menu item
            return x
        rows = [row(4, 6), row(1, 13), row(3, 13), row(12, 13, 10), row(1, 13)]
        seq = SimpleNamespace(result=1, behavior=[(0., 0.)]*5, rows=rows, advantages=np.zeros(5))
        stats = measure([seq], {11})
        self.assertEqual(stats['program_to_run']['median'], 2.)
        self.assertAlmostEqual(stats['program_to_next_main_after_run']['gae'], .8**3)
        rows[2][6] += 2
        self.assertNotIn('program_to_run', measure([seq], {11}))
        rows[2][6] -= 1
        rows[0][53] = 13
        self.assertNotIn('program_to_run', measure([seq], {11}))

    def test_singletons_never_cut_or_extend_the_horizon(self):
        # Main, singleton, four voluntary responses, main, singleton.
        values = [0., -.8, .25, .25, .5, .75, .75, -.4]
        seq = SimpleNamespace(result=1, behavior=[(0., v) for v in values],
                              rows=[[0, 1 if i in (1, 7) else 2, 0, 0, 1, 1, 0,
                                     2 if i in (0, 6) else 3] for i in range(8)],
                              advantages=np.zeros(8))
        stats = measure([seq])
        self.assertEqual(stats['all']['count'], 6)
        self.assertEqual(stats['main']['mean_span'], 3.5)
        self.assertEqual(stats['delayed']['main'], 1)
        self.assertAlmostEqual(stats['delayed']['gae'], .8**4)
        self.assertEqual(stats['delayed']['up'], 1.)
