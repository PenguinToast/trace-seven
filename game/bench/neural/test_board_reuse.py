"""Safety boundaries for the offline board projection reuse estimate."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from board_reuse import LENGTH, Measure, layout


def row(pieces, source=0, target=0, side=0):
    b = len(pieces)
    words = np.zeros(52 + 33*b + 36, dtype='<i2')
    words[:5] = (b, 1, -1, 0, side)
    words[52:52+32*b] = np.asarray(pieces).ravel()
    words[52+32*b:56+32*b] = (0, 1, source, target)
    words[-b:] = -1
    return words


class BoardReuseTest(unittest.TestCase):
    def test_reordered_hidden_pieces_keep_positions_and_two_way_link_exclusion(self):
        left, right, host, server, child = np.zeros((5, 32), dtype='<i2')
        left[1], right[1], right[3] = 7, 7, 2
        host[1], server[1], child[1] = 16, 14, 17
        child[20:22] = (3, 4)
        rows = [row([left, right, host, server, child], 2, 1),
                row([right, left, host, server, child], 1, 2)]
        keep, inverse, stats = layout(rows)
        self.assertEqual(keep.tolist(), [0, 1, 2, 3, 4, 7, 8, 9])
        self.assertEqual(inverse.tolist(), [0, 1, 2, 3, 4, 1, 0, 5, 6, 7])
        self.assertEqual(stats['receiver_only'], 4)
        self.assertEqual(stats['senders'], 2)
        self.assertEqual(stats['saved'], 2)
        self.assertEqual(stats['saved_same_slot'], 0)
        self.assertEqual(stats['pointers_to_duplicates'], 2)

    def test_local_pointer_cannot_cross_into_the_next_board(self):
        piece = np.zeros(32, dtype='<i2')
        piece[1] = 14
        first = row([piece])
        for offset in (52+20, 52+21, 52+32+2, 52+32+3):
            bad = first.copy()
            bad[offset] = 2
            with self.subTest(offset=offset), self.assertRaisesRegex(ValueError, 'leaves'):
                layout([bad, first])

    def test_partial_blocks_never_share_across_seats_or_count_padded_steps(self):
        piece = np.zeros(32, dtype='<i2')
        piece[1] = 1
        probe = Measure()
        for _ in range(LENGTH + 1):
            for seat, side in enumerate(('corp', 'runner')):
                probe.observe([dict(i=0, side=side, row=row([piece], side=seat).tobytes())])
        proof = dict(complete=1, games=1, rows=2*(LENGTH+1), mismatched=[], unsupported=[])
        rng = np.random.default_rng(17)
        with self.assertRaisesRegex(ValueError, 'full audited replay'):
            probe.finish(dict(proof, mismatched=[0]), rng)
        counts, epochs = probe.finish(proof, rng)
        self.assertEqual(counts['blocks'], 4)
        self.assertEqual(counts['live'], proof['rows'])
        self.assertEqual(counts['saved'], 2*(LENGTH-1))
        self.assertEqual(counts['saved_same_slot'], counts['saved'])
        self.assertEqual(counts['saved_registration'], counts['saved'])
        self.assertEqual(epochs, [dict(batches=1, allocated=4*LENGTH, padding=2*(LENGTH-1))]*2)


if __name__ == '__main__':
    unittest.main()
