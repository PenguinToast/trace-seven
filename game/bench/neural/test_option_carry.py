"""Verify redraw likelihoods against full hidden-code and action sums."""
from itertools import product
import json
from math import log
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_carry import Carry


class TwoTurnCarry(unittest.TestCase):
    def setUp(self):
        self.prior = np.array([.3, .1, .2, .4])
        self.a = np.array([[.9, .1], [.6, .4], [.2, .8], [.1, .9]])
        self.b = np.array([[.5, .3, .2], [.25, .6, .15], [.3, .1, .6], [.05, .15, .8]])

    def test_full_joint_probabilities_and_prefix_marginals(self):
        menus = [self.a, self.a[::-1], self.b, self.a[:, ::-1]]
        total_p = total_q = exact = integrated = 0.
        for path in product(range(2), range(2), range(3), range(2)):
            player = Carry()
            first = np.ones(4)
            second = np.ones(4)
            expected_tv = expected_kl = 0.
            for i, (menu, action) in enumerate(zip(menus, path, strict=True)):
                if i >= 2:
                    def marginal(likelihood):
                        weights = self.prior * likelihood
                        return weights @ menu / weights.sum()

                    p, q = marginal(first*second), marginal(second)
                    expected_tv += np.abs(p-q).sum()/2
                    expected_kl += p @ np.log(p/q)
                    second *= menu[:, action]
                else:
                    first *= menu[:, action]
                # Later manager suggestions deliberately conflict with the opening.
                prior = self.prior if not i else self.prior[::-1]
                self.assertIsNone(player.observe(2+i//2, i == 0, np.log(prior), np.log(menu), action))
                if i < 2:
                    self.assertEqual(player.report(), dict(windows=1, crossed=0, next=0,
                                                           tv=0., kl=0., ratio=0.))
            held = sum(self.prior[k]*first[k]*second[k] for k in range(4))
            redraw = sum(self.prior[k]*first[k]*self.prior[j]*second[j]
                         for k, j in product(range(4), repeat=2))
            row = json.loads(json.dumps(player.report(), allow_nan=False))
            self.assertEqual((row['windows'], row['crossed'], row['next']), (1, 1, 2))
            self.assertAlmostEqual(row['ratio'], log(held/redraw), places=12)
            self.assertAlmostEqual(row['tv'], expected_tv, places=12)
            self.assertAlmostEqual(row['kl'], expected_kl, places=12)
            total_p += held
            total_q += redraw
            exact += held*log(held/redraw)
            integrated += held*row['kl']
        self.assertAlmostEqual(total_p, 1.)
        self.assertAlmostEqual(total_q, 1.)
        self.assertGreater(exact, 0.)
        self.assertAlmostEqual(exact, integrated, places=12)

    def test_skipped_rounds_and_unpaired_final_turn(self):
        actor = Carry()
        self.assertEqual(actor.report(), dict(windows=0, crossed=0, next=0, tv=0., kl=0., ratio=0.))
        expected = 0.
        for turn, prior, cross in [(1, self.prior, True), (4, self.prior, False),
                                   (8, self.prior[::-1], True), (10, self.prior, False)]:
            actor.observe(turn, True, np.log(prior), np.log(self.a), 1)
            if cross:
                actor.observe(turn+1, False, None, np.log(self.b), 2)
                joint = prior @ (self.a[:, 1]*self.b[:, 2])
                expected += log(joint/((prior @ self.a[:, 1])*(prior @ self.b[:, 2])))
        row = actor.report()
        self.assertEqual((row['windows'], row['crossed'], row['next']), (4, 2, 2))
        self.assertAlmostEqual(row['ratio'], expected, places=12)

    def test_reject_wrong_turn_boundary_or_malformed_menu(self):
        actor = Carry()
        args = [3, True, np.log(self.prior), np.log(self.a), 1]
        for key, value in ((0, 0), (1, False), (2, np.zeros(4)), (3, np.log(self.b[:3])),
                           (3, np.full((4, 2), -np.inf)), (3, np.zeros((4, 1))), (4, 2)):
            bad = args.copy()
            bad[key] = value
            with self.assertRaises(ValueError):
                actor.observe(*bad)
        actor.observe(*args)
        for turn, reset in ((2, False), (3, True), (4, True), (5, False), (7, False)):
            with self.assertRaises(ValueError):
                actor.observe(turn, reset, *args[2:])
        self.assertEqual(actor.report()['windows'], 1)

    def test_code_can_recover_after_extremely_unlikely_action(self):
        actor = Carry()
        rows = np.array([[0., -900.], [-900., 0.]]*2, dtype=np.float32)
        actor.observe(1, True, np.log(self.prior), rows, 0)
        actor.observe(2, False, None, rows, 1)
        result = actor.report()
        self.assertAlmostEqual(result['ratio'], -900. + log(4.), places=11)
        self.assertAlmostEqual(result['kl'], log(2.))
        self.assertAlmostEqual(result['tv'], .5)
        actor.observe(2, False, None, rows, 0)
        # Both codes explain the second turn equally after opposite moves.
        self.assertAlmostEqual(actor.report()['ratio'], 0., places=11)


if __name__ == '__main__':
    unittest.main()
