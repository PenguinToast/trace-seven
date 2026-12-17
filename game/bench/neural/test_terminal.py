"""Critic-only terminal blending and decision-clock diagnostics."""
import json
import math
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit
from terminal import blend, diagnostics


def trajectory(side, outcome, menus, values):
    rows = [np.array([1, n, 0, 0, side], dtype=np.int16) for n in menus]
    behavior = [(-math.log(n), float(v), np.array([i], dtype=np.float32))
                for i, (n, v) in enumerate(zip(menus, values, strict=True))]
    seq = Sequence(rows, outcome, behavior)
    credit(seq, .8, .95)
    return seq


class TerminalTests(unittest.TestCase):
    def test_blend_is_applied_once_after_recursion_including_forced_prompts(self):
        for side, result in [(0, 1), (1, -1)]:
            seq = trajectory(side, result, [2, 1, 2, 2, 1], [.4, -.7, .2, -.3, 0.])
            targets = seq.returns
            original = targets.copy()
            actor = seq.advantages.copy()
            rows = [r.copy() for r in seq.rows]
            old = [(p, v, h.copy()) for p, v, h in seq.behavior]
            before = diagnostics([seq])
            blend(seq, 0)
            self.assertEqual(original.tobytes(), targets.tobytes())
            blend(seq, .15)
            self.assertIs(targets, seq.returns)
            np.testing.assert_allclose(targets, .85 * original + .15 * result, atol=1e-7)
            self.assertNotEqual(original[1], targets[1])
            self.assertEqual(targets[0], targets[1])
            self.assertEqual(diagnostics([seq]), before)
            self.assertEqual(seq.result, result)
            np.testing.assert_array_equal(seq.advantages, actor)
            for row, saved in zip(seq.rows, rows, strict=True):
                np.testing.assert_array_equal(row, saved)
            for (p, v, h), (op, ov, oh) in zip(seq.behavior, old, strict=True):
                self.assertEqual((p, v), (op, ov))
                np.testing.assert_array_equal(h, oh)
            credit(seq, .8, .95)
            blend(seq, 1)
            np.testing.assert_array_equal(seq.returns, np.full(len(rows), result))

    def test_diagnostics_use_equal_game_weight_and_separate_seat_probabilities(self):
        # One completely wrong forecast and three perfect ones give each
        # game one vote. Advantage RMS squares before averaging across games.
        short = trajectory(1, -1, [2], [1.])
        long = trajectory(1, 1, [2, 3, 2], [1., 1., 1.])
        corp = trajectory(0, 1, [2], [-.5])
        summary = diagnostics(iter([short, long, corp]))
        r = summary['runner']['0-19']
        self.assertEqual((r['games'], r['count']), (2, 4))
        self.assertEqual((r['brier'], r['bias']), (.5, .5))
        self.assertAlmostEqual(r['advantage_rms'], math.sqrt(2.))
        self.assertEqual(summary['corp']['0-19'],
                         dict(games=1, count=1, brier=.5625, bias=-.75, advantage_rms=1.5))

    def test_bands_count_only_later_voluntary_menus(self):
        # There are exactly 80 later choices at the first observation.
        # Interleaved and trailing forced prompts are deliberately wrong.
        values = [-1.] + [0.] * 60 + [1.] * 20
        dense = trajectory(0, 1, [2] * 81, values)
        spaced = trajectory(0, 1, [2, 1] * 81, [v for x in values for v in (x, -1.)])
        self.assertEqual(diagnostics([dense]), diagnostics([spaced]))
        report = diagnostics([spaced])['corp']
        for band, count, error in [('0-19', 20, 0.), ('20-79', 60, -.5), ('80+', 1, -1.)]:
            self.assertEqual((report[band]['games'], report[band]['count']), (1, count))
            self.assertEqual(report[band]['bias'], error)
            self.assertEqual(report[band]['brier'], error**2)
        # With every old value zero, only the direct outcome survives.
        zeros = trajectory(1, -1, [2] * 81, [0.] * 81)
        blend(zeros, .15)
        self.assertAlmostEqual(zeros.returns[0], -(.15 + .85 * .95**80))

    def test_empty_and_all_forced_have_no_forecast_votes(self):
        empty = diagnostics([])
        self.assertEqual(empty, diagnostics([trajectory(1, 1, [1, 1], [-1., -.8])]))
        for seat in ('corp', 'runner'):
            for band in ('0-19', '20-79', '80+'):
                self.assertEqual(empty[seat][band],
                                 dict(games=0, count=0, brier=None, bias=None, advantage_rms=None))
        json.dumps(empty, allow_nan=False)

    def test_reject_invalid_or_aliased_trajectories_before_mutating(self):
        seq = trajectory(1, -1, [2, 1], [0., .25])
        saved = seq.returns.copy()
        for weight in (-.1, 1.05, math.nan, math.inf, True, '0.15'):
            self.assertRaises(ValueError, blend, seq, weight)
        np.testing.assert_array_equal(seq.returns, saved)
        for fault in ('no-credit', 'unfinished', 'mixed', 'menu', 'nan', 'short', 'alias'):
            with self.subTest(fault=fault):
                seq = trajectory(0, 1, [2, 2], [0., .1])
                if fault == 'no-credit':
                    seq.advantages = None
                elif fault == 'unfinished':
                    seq.result = 0
                elif fault == 'mixed':
                    seq.rows[-1][4] = 1
                elif fault == 'menu':
                    seq.rows[-1][1] = 0
                elif fault == 'nan':
                    seq.behavior[-1] = (0., math.nan, None)
                elif fault == 'short':
                    seq.behavior.pop()
                else:
                    seq.advantages = seq.returns.view()
                saved = seq.returns.copy()
                self.assertRaises(ValueError, blend, seq, .15)
                self.assertRaises(ValueError, diagnostics, [seq])
                np.testing.assert_array_equal(seq.returns, saved)


if __name__ == '__main__':
    unittest.main()
