"""Test the turn-conditioned credit comparison independently of the archived games."""
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_innovation as probe


TURNS = np.array([[1, 0], [1, 1], [1, 1], [2, 1], [2, 1], [3, 0]])
V = np.array([.2, -.3, .1, .6, -.9, .8], np.float32).astype(float)


class TurnInnovation(unittest.TestCase):
    def test_turn_change_uses_both_fields_and_never_counts_first_row(self):
        row = probe.summarize(V.astype(np.float32), -1, TURNS)
        terms = dict(zip(probe.FIELDS, row, strict=True))
        self.assertEqual(row.dtype, np.float64)
        self.assertEqual(terms['choices'], 6)
        self.assertEqual(terms['within_n'], 2)
        self.assertEqual(terms['boundary_n'], 3)
        self.assertEqual(terms['runner_start_n'], 2)
        self.assertAlmostEqual(terms['runner_start_v'], V[1]+V[3])
        self.assertAlmostEqual(terms['within_d2'], (V[2]-V[1])**2+(V[4]-V[3])**2)
        only = probe.summarize([.5], -1, [[1, 0]])
        self.assertEqual(only[0], 1)
        self.assertEqual(only[-6], 2.25)
        self.assertEqual(np.count_nonzero(only), 2)

    def test_forecast_and_actor_match_direct_recalculation_with_original_baselines(self):
        z = -1
        d = np.diff(V, prepend=V[0])
        within = np.array([False, False, True, False, True, False])
        row = probe.summarize(V, z, TURNS)
        controls = dict(matched=.31, fitted=.72, affine=[.2, .6])
        scored = probe._score(np.tile(row, (3, 1)), controls)

        def brier(q):
            return np.mean(np.square((q[1:]-z)/2))

        def raw_actor(q):
            # Direct discounted mixture of future bootstraps and actual terminal.
            return np.array([sum(.2*.8**(j-i-1)*q[j] for j in range(i+1, len(q))) +
                             .8**(len(q)-i-1)*z-V[i] for i in range(len(q))])

        candidate = V-.5*d*within
        self.assertAlmostEqual(scored['candidate_brier']['estimate'], brier(candidate))
        for key, q in dict(ordinary=V, matched=V-.31*d, fitted=V-.72*d, affine=.2+.6*V).items():
            self.assertAlmostEqual(scored['improvement_vs'][key]['estimate'], brier(q)-brier(candidate))
        self.assertAlmostEqual(scored['primary']['estimate'], brier(V-.31*d)-brier(candidate))
        for key, q in dict(ordinary=V, matched=V-.31*d, within=candidate).items():
            mse = np.square(raw_actor(q)-(z-V)).mean()
            self.assertAlmostEqual(scored['actor'][key+'_mse']['estimate'], mse)

    def test_split_and_paired_resampling_keep_all_four_learners_together(self):
        plus = probe.summarize(V, 1, TURNS)
        minus = probe.summarize(V, -1, TURNS)
        grid = np.tile(plus, (4, 430, 1))
        grid[2:] = minus
        base = probe.report(grid)
        json.dumps(base, allow_nan=False)
        self.assertEqual(base['fit_registrations'], 286)
        self.assertEqual(base['check_registrations'], 144)
        self.assertEqual(base['held']['choices'], 4*144*6)
        k = base['controls']['matched']
        self.assertAlmostEqual(k*k*np.square(np.diff(V)).sum(), .25*plus[probe.FIELDS.index('within_d2')])
        a, b = base['controls']['affine']
        self.assertTrue(0 <= b <= 1-abs(a))
        grid[:, ::6] = grid[::-1, ::6].copy()
        paired = probe.report(grid)
        self.assertEqual(base['held'], paired['held'])
        self.assertEqual(base['controls'], paired['controls'])
        self.assertNotEqual(base['by_lane'], paired['by_lane'])
        grid[:, ::3] = minus
        changed = probe.report(grid)
        self.assertEqual(base['controls'], changed['controls'])
        self.assertNotEqual(base['held']['primary'], changed['held']['primary'])

    def test_invalid_trajectory_and_inconsistent_counts_fail(self):
        for v, z, t in [(V, 0, TURNS), (V, 1, TURNS[::-1]), (V, 1, TURNS+2), (V, 1, TURNS[1:]),
                        (V*2, 1, TURNS), (V*np.nan, 1, TURNS), (V, True, TURNS)]:
            with self.assertRaises(ValueError):
                probe.summarize(v, z, t)
        grid = np.tile(probe.summarize(V, 1, TURNS), (4, 430, 1))
        grid[0, 100, 0] += 1
        with self.assertRaisesRegex(ValueError, 'accounting'):
            probe.report(grid)
        with self.assertRaisesRegex(ValueError, 'capture'):
            probe.report(grid[:, 1:])


if __name__ == '__main__':
    unittest.main()
