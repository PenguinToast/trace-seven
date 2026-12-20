"""Differential checks for the Rust group builder. Set TRACE7_UNION_LIBRARY."""
from collections import Counter
import os
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from union_cost import signatures
from union_pack import build

LIBRARY = os.getenv('TRACE7_UNION_LIBRARY')


def sample():
    """Include partially or wholly padded groups and identical overlapping cards."""
    rng = np.random.default_rng(604)
    boards = [np.zeros((1, 32), dtype=np.int16)]
    menus = [np.zeros((1, 36), dtype=np.int16)]
    info, indices = [], []
    b = a = 1
    for length in (1, 2, 7, 8, 9, 15, 16, 31, 32, 37):
        for start in range(0, length, 16):
            indices.append(len(info) + np.minimum(np.arange(16), length - start - 1))
            for t in range(min(16, length-start)):
                count, moves = map(int, rng.integers(8, 75, 2))
                board = np.zeros((count, 32), dtype=np.int16)
                board[:, 0] = rng.integers(0, 5, count)
                board[:, 1] = 11
                board[:, 22] = t % 3
                for c in [20, 21]:
                    send = rng.random(count) < .25
                    board[send, c] = rng.integers(1, count+1, int(send.sum()))
                action = np.zeros((moves, 36), dtype=np.int16)
                action[:, 1] = 4
                action[:, 2:4] = rng.integers(0, count+1, (moves, 2))
                action[::2, 2:4] = 0
                info.append([b, count, a, moves, 0, 0])
                boards.append(board)
                menus.append(action)
                b += count
                a += moves
    return (np.concatenate(boards), np.concatenate(menus),
            np.array(info, dtype=np.int64), np.array(indices, dtype=np.int64))


def reference(board, actions, info, indices, size):
    entries, offsets = [], [0]
    for steps in indices.reshape(-1, size):
        seen = {}
        for t, step in enumerate(steps):
            b, n, a, m = info[step, :4]
            head = np.zeros(52, dtype=np.int16)
            head[:2] = n, m
            row = (head.tobytes() + board[b:b+n].tobytes() + actions[a:a+m].tobytes()
                   + b'\xff\xff'*n)
            counts = Counter()
            for j, key in enumerate(signatures(row)):
                k = key, counts[key]
                counts[key] += 1
                if k not in seen:
                    seen[k] = len(entries)
                    entries.append([t, j if j < n else n-1-j, 0])
                entries[seen[k]][2] |= 1 << t
        offsets.append(len(entries))
    return entries, offsets


class UnionPackTests(unittest.TestCase):
    def test_refuse_missing_library_or_wrong_strides_before_passing_raw_pointers(self):
        b, a, info, indices = sample()
        with self.assertRaisesRegex(ValueError, 'local'):
            build(b, a, info, indices, 8, None)
        with self.assertRaisesRegex(ValueError, 'Resident'):
            build(b[:, ::-1], a, info, indices, 8, LIBRARY)
        with self.assertRaisesRegex(ValueError, 'Resident'):
            build(b, a, info.astype(np.int32), indices, 8, LIBRARY)
        with self.assertRaisesRegex(ValueError, 'steps'):
            build(b, a, info, indices, 4, LIBRARY)

    @unittest.skipUnless(LIBRARY, 'Requires the union_pack cdylib')
    def test_ordered_slots_multiplicity_links_and_every_visibility_bit(self):
        inputs = sample()
        copies = [x.copy() for x in inputs]
        for size in (8, 16):
            entries, offsets = build(*inputs, size, LIBRARY)
            self.assertEqual((entries.dtype, offsets.dtype), (np.int32, np.int64))
            self.assertTrue(entries.flags.c_contiguous and offsets.flags.c_contiguous)
            expected, bounds = reference(*inputs, size)
            np.testing.assert_array_equal(entries, expected)
            np.testing.assert_array_equal(offsets, bounds)
            self.assertTrue((entries[:offsets[1], 2] == (1 << size)-1).all())
        for x, y in zip(inputs, copies, strict=True):
            np.testing.assert_array_equal(x, y)

    @unittest.skipUnless(LIBRARY, 'Requires the union_pack cdylib')
    def test_invalid_metadata_out_of_frame_pointers_and_nonterminal_padding(self):
        for i, row, col, bad in [(0, 0, 0, 1), (0, 1, 20, -1), (0, 1, 21, 32767),
                                 (1, 1, 2, -1), (1, 1, 3, 32767), (1, 1, 1, 0),
                                 (2, 0, 0, 0), (2, 0, 1, 0), (2, 1, 2, 1),
                                 (3, 3, 2, 5), (3, 0, 0, -1), (3, -1, -1, 0)]:
            with self.subTest(index=(i, row, col), bad=bad):
                inputs = sample()
                inputs[i][row, col] = bad
                with self.assertRaises(ValueError):
                    build(*inputs, 8, LIBRARY)


if __name__ == '__main__':
    unittest.main()
