"""Invariants of the CPU-only PPO batch ordering experiment."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from seat_order import reorder


def block(side, *counts, start=0):
    rows = [np.array([5, count, 0, 0, side], dtype=np.int16) for count in counts]
    return SimpleNamespace(rows=rows), start


def batch(corp, runner):
    return ([block(0, 3) for _ in range(corp)] + [block(1, 2) for _ in range(runner)]
            + [block(1, 1) for _ in range(64 - corp - runner)])


class SeatOrderTest(unittest.TestCase):
    def check_order(self, groups, expected, length=16):
        original = [id(g) for g in groups]
        blocks = [[id(b) for b in g] for g in groups]
        result = reorder(iter(groups), length)
        self.assertEqual([id(g) for g in result], [original[i] for i in expected])
        self.assertEqual([id(g) for g in groups], original)
        self.assertEqual([[id(b) for b in g] for g in groups], blocks)

    def test_ties_use_shuffled_order_and_tail_has_no_vote(self):
        # Full batches have a 50% target. Each pure batch is equally far
        # away initially, then the equal-sized opposite batch balances it.
        groups = [batch(1, 0), batch(2, 0), batch(0, 1), batch(0, 2)]
        tail = [block(1, 2) for _ in range(63)]
        self.check_order(groups + [tail], [0, 2, 1, 3, 4])
        self.check_order(groups[::-1], [0, 2, 1, 3])

    def test_fraction_uses_real_voluntary_rows_in_each_block(self):
        # Four of 14 choices belong to Runner. An all-Corp batch is
        # closer to 4/14 than 3/5, even with more absolute excess rows.
        one = batch(0, 0)
        one[0] = block(1, 2, 2, 1, 2, start=1)
        other = batch(2, 1)
        other[3] = block(1, 2, 2)
        self.check_order([one, batch(8, 0), other], [1, 2, 0], length=2)

    def test_no_voluntary_decisions_and_single_pass_inputs(self):
        self.check_order([], [])
        self.check_order([[block(0, 2)]], [0])
        self.check_order([batch(0, 0), batch(0, 0)], [0, 1])
        self.check_order([batch(0, 4), batch(0, 2), batch(0, 1)], [0, 1, 2])
        self.check_order([batch(0, 1), batch(0, 0), batch(1, 1), batch(1, 0)], [2, 1, 0, 3])

    def test_reject_unexpected_batch_boundaries(self):
        with self.assertRaises(ValueError):
            reorder([[block(0, 2)], batch(0, 1)])
        with self.assertRaises(ValueError):
            reorder([batch(0, 1)], length=0)


if __name__ == '__main__':
    unittest.main()
