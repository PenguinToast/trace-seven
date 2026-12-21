"""Differential checks for E1014. Run from game/ after the private Linux build."""
import ctypes as ct
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_cache as cache
from credit_cache import stock


def fixture():
    # The receiver at slot four stays byte-identical. Its ordered incoming
    # signatures change even when the same multiset of senders survives.
    rows = []
    for i in range(sum(stock.SEATS)):
        phase = i % 9
        board = 5 if phase == 6 else 7
        moves = 1 if phase == 4 else 3
        row = (ct.c_int16*(52+33*board+36*moves))()
        row[:5] = (board, moves, i % moves, 0, 0)
        for j in range(board):
            k = 52+32*j
            row[k:k+2] = (5, 11)
            if j < 3:
                row[k] = ((2, 1, 1) if phase == 2 else (1, 1, 2))[j]
                row[k+20] = 4
            if j == 3:
                row[k] = 3
            if j == 4:
                row[k+1] = 22
        if phase == 3:   # Remove one indistinguishable sender.
            row[72] = 0
        if phase == 4:   # Same receiver, different channel.
            row[72], row[73] = 0, 4
        if phase == 5:   # Same links and channel, different sender features.
            row[52+31] = 17
        if phase == 8:   # Pointer changes do not affect sender identity.
            row[72] = 5
        for j in range(moves):
            k = 52+32*board+36*j
            row[k:k+4] = (1, 2, j+1, 4)
        row[-board:] = [-1]*board
        rows.append(row)
    return rows


@unittest.skipUnless(sys.platform == 'linux' and cache.CANDIDATE.is_file(), 'Requires E1014 Linux build')
class CacheTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cache.limits()
        cls.control, cls.candidate = cache.libraries()

    def test_order_channel_multiplicity_and_board_regrowth(self):
        rows = fixture()
        peaks = stock.maxima(rows)
        gold = stock.stage(self.control, rows, 32, peaks, fused=True)
        for width in (1, 2, 32, 256):
            with self.subTest(width=width):
                self.assertEqual(stock.stage(self.candidate, rows, width, peaks, fused=True), gold)
        # Prove the oracle is sensitive to the invisible-to-receiver change.
        rows[2][52], rows[2][52+64] = 1, 2
        changed = stock.stage(self.control, rows, 32, peaks, fused=True)
        self.assertNotEqual(gold, changed)
        self.assertEqual(stock.stage(self.candidate, rows, 32, peaks, fused=True), changed)

    def test_repeated_row_does_not_mask_late_invalid_link_or_choice(self):
        rows = fixture()
        rows[-1] = type(rows[-2]).from_buffer_copy(rows[-2])
        for index, bad in ((72, rows[-1][0]+1), (73, -1), (2, rows[-1][1])):
            original = rows[-1][index]
            rows[-1][index] = bad
            for path in (self.control, self.candidate):
                with self.subTest(index=index, path=path):
                    stock.stage(path, rows, 1, None, fused=True, reject=True)
            rows[-1][index] = original


if __name__ == '__main__':
    unittest.main()
