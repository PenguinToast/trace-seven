"""Check the invariants of E519's shape-constrained block exchange."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from seat_balance import balance
from seat_order import reorder


def blocks(side, board=48, actions=5):
    return [(SimpleNamespace(rows=[(board, actions, -1, 0, side)] * 16), 0) for _ in range(64)]


class SeatBalanceTest(unittest.TestCase):
    def test_match_compatible_blocks_without_losing_maxima_or_partial_tail(self):
        left, right = blocks(0), blocks(1)
        left[0] = blocks(0, board=92)[0]
        right[1] = blocks(1, actions=23)[0]
        tail = blocks(1)[:5]
        groups = [left, right, tail]
        result = balance(groups)
        self.assertEqual([sum(seq.rows[0][4] for seq, _ in g) for g in result], [32, 32, 5])
        self.assertEqual([sum(seq.rows[0][4] for seq, _ in g) for g in groups], [0, 64, 5])
        self.assertIs(result[0][0], left[0])
        self.assertIs(result[1][1], right[1])
        self.assertEqual(list(map(id, result[2])), list(map(id, tail)))
        self.assertCountEqual([id(b) for g in groups for b in g], [id(b) for g in result for b in g])

    def test_incompatible_shapes_and_forced_rows_stay_put(self):
        for groups in ([blocks(1, board=80), blocks(0, actions=18)],
                       [blocks(0), blocks(1, actions=1)], [blocks(0, actions=1), blocks(1, actions=1)]):
            self.assertEqual([[id(pair) for pair in group] for group in balance(groups)],
                             [[id(pair) for pair in group] for group in groups])

    def test_interleaving_preserves_each_seats_original_order_and_identity(self):
        groups = [blocks(i) for i in (0, 0, 0, 1, 1, 1)]
        empty, tail = blocks(0, actions=1), blocks(1)[:2]
        original = groups[:1]+[empty]+groups[1:]+[tail]
        want = [groups[0], empty, groups[3], groups[1], groups[4], groups[2], groups[5], tail]
        self.assertEqual(list(map(id, reorder(iter(original), interleave=True))), list(map(id, want)))


if __name__ == '__main__':
    unittest.main()
