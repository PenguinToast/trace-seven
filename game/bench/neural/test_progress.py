import sys
from pathlib import Path
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit
from progress import add_progress, advantage_rms, ordinary_stats, score_weight


def seat(side):
    rows = []
    for count, corp, runner in [(3, 0, 0), (1, 0, 0), (2, 2, 0), (1, 2, 0)]:
        row = np.zeros(52, dtype=np.int16)
        row[1], row[4], row[11], row[19] = count, side, corp, runner
        rows.append(row)
    seq = Sequence(rows, 1 if side else -1, [(0, .5, None)] * 4)
    credit(seq, .8, 1)
    return seq


class ProgressTest(unittest.TestCase):
    def test_advantage_rms_uses_each_voluntary_decision_once_per_seat(self):
        corp, runner = seat(0), seat(1)
        corp.advantages[:] = [-1, 20, 0, 30]
        runner.advantages[:] = [.5, 12, -.5, 16]
        self.assertEqual(advantage_rms([corp, runner]), {'corp': .707107, 'runner': .5})
        self.assertEqual(advantage_rms([runner]), {'runner': .5})

    def test_forced_points_and_terminal_points_reach_only_the_correct_decisions(self):
        for side, sign in enumerate((1, -1)):
            seq = seat(side)
            before = seq.advantages.copy()
            add_progress(seq, [2, 3], 1., decay=.5)
            np.testing.assert_allclose(seq.advantages - before,
                                       np.array([2/3 - .5, 0., -1., 0.]) * sign, atol=1e-6)
            np.testing.assert_array_equal(seq.returns, [seq.result] * 4)
        self.assertEqual(score_weight(.4, 512, 256), .2)
        self.assertEqual(score_weight(.4, 512, 512), 0.)
        self.assertEqual(score_weight(.4, 1024, 768, 512), .2)
        self.assertEqual(score_weight(.4, 1024, 256, 512), 0.)
        with self.assertRaises(ValueError):
            score_weight(.4, 512, 768, 512)
        seq = seat(0)
        before = seq.advantages.copy()
        add_progress(seq, [2, 3], score_weight(1., 512, 513))
        np.testing.assert_array_equal(seq.advantages, before)

    def test_only_ordinary_learner_seats_supply_outcome_diagnostics(self):
        jobs = [dict(corp='net', runner='past'), dict(corp='net', runner='net', practice=True)]
        results = [dict(points=[2, 7], winner='runner')] * 2
        records = ordinary_stats([(0, seat(0)), (1, seat(0)), (1, seat(1))], jobs, results)
        self.assertEqual(records, {'corp': dict(seats=1, wins=0, points=2, positive=1, four_plus=0, brier=.5625)})
        with self.assertRaises(ValueError):
            ordinary_stats([(0, seat(1))], jobs, results)
