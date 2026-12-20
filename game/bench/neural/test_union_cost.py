"""Union slots must preserve the local graph, action bindings and softmax mass."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import union_cost as union


def observation(ids, links=(), source=0, target=0):
    board = np.zeros((len(ids), 32), dtype='<i2')
    board[:, 0], board[:, 1] = ids, 1
    for sender, recipient in links:
        board[sender-1, 20] = recipient
    action = np.zeros(36, dtype='<i2')
    action[1:4] = 3, source, target
    head = np.zeros(52, dtype='<i2')
    head[:2] = len(ids), 1
    return head.tobytes()+board.tobytes()+action.tobytes()+b'\xff\xff'*len(ids)


class UnionTests(unittest.TestCase):
    def test_one_hop_inbox_and_both_move_bindings(self):
        def chain(first, source=2, target=3):
            return union.signatures(observation([first, 7, 8], [(1, 2), (2, 3)], source, target))
        a, b = chain(4), chain(5)
        self.assertNotEqual(a[1], b[1])
        self.assertEqual(a[2], b[2])  # messages sent before the first receive
        self.assertNotEqual(a[3], b[3])
        self.assertNotEqual(a[3], chain(4, target=1)[3])
        self.assertEqual(a[3], union.signatures(observation([8, 4, 7], [(2, 3), (3, 1)], 3, 1))[3])
        for row in [observation([1], [(1, 2)]), observation([1], target=-1)]:
            with self.assertRaisesRegex(ValueError, 'Nonlocal'):
                union.signatures(row)

    def test_multiset_union_repeats_short_tail_and_charges_masked_products(self):
        a = observation([3, 3, 4])
        b = observation([3, 4, 4])
        widths = union.widths([a, b, b])
        self.assertEqual(widths[2], (5,) + (4,)*7)
        self.assertEqual(widths[16], (5,))
        seq = SimpleNamespace(rows=[(3, 1)]*3)
        reference = {k: dict(live=3*m, allocated=16*m) for k, m in
                     [('steps', 1), ('board', 3), ('actions', 1)]}
        report = union.estimate([[(seq, 0)]], {(id(seq), 0): widths}, reference)
        two = report['groups'][2]
        self.assertEqual((two['union_rows'], two['allocated']), (33, 40))
        self.assertEqual(two['attention_ratio'], 80/64)
        self.assertEqual(two['forward_saving'],
                         (24*union.KV - 16*union.ATTENTION)/report['dense_macs'])
        self.assertEqual(two['peak_mask_bytes'], 80*union.T)
        reference['actions']['allocated'] += 1
        with self.assertRaisesRegex(ValueError, 'Shuffle'):
            union.estimate([[(seq, 0)]], {(id(seq), 0): widths}, reference)


if __name__ == '__main__':
    unittest.main()
