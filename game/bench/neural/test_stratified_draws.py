from collections import Counter
from itertools import permutations
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from stratified_draws import DrawBook, SIZE, stratify


def menu(*kinds):
    row = np.zeros(52 + 33 + 36*len(kinds), np.int16)
    row[:2] = [1, len(kinds)]
    row[85:-1:36] = kinds
    return row


class DrawTest(unittest.TestCase):
    def test_every_game_keeps_its_jitter_and_each_stratum_equally_often(self):
        draws = [0, SIZE//4+3, SIZE//2+8, SIZE-1]
        count = [Counter() for _ in draws]
        for order in permutations(range(4)):
            out = draws.copy()
            stratify(out, list(range(4)), lambda items: items.__setitem__(slice(None), order), Counter())
            for i, value in enumerate(out):
                high, low = divmod(value, SIZE//4)
                self.assertEqual(low, draws[i] % (SIZE//4))
                count[i][high] += 1
        self.assertEqual(count, [Counter({i: 6 for i in range(4)})]*4)

    def test_only_ordered_pairs_in_same_seat_share_strata(self):
        rows = [menu(2, 4) for _ in range(40)] + [menu(4, 2), menu(2, 2), menu(3), menu(1, 2, 3)]
        seats = [(i, 'corp' if i != 39 else 'runner') for i in range(len(rows))]
        raw = np.zeros(len(rows), np.float32)
        first = DrawBook(31, 10)
        mixed = first.mix(seats, rows, raw)
        for row in rows:
            row[-1] = 41
        second = DrawBook(31, 10)
        np.testing.assert_array_equal(mixed, second.mix(seats, rows, raw))
        self.assertEqual(first.seal(), second.seal())
        self.assertEqual(first.widths, {32: 32, 4: 4, 2: 2})
        for begin, size in [(0, 32), (32, 4), (36, 2)]:
            np.testing.assert_array_equal(np.sort(mixed[begin:begin+size])*size, np.arange(size))
        np.testing.assert_array_equal(mixed[38:], raw[38:])
        self.assertEqual((first.choices, first.eligible), (43, 41))

    def test_repair_by_subset_and_seat_handles_longer_history(self):
        book = DrawBook(1, 2)
        rows = [menu(4, 3)]*2
        raw = np.array([.5, .75], np.float32)
        first = book.mix([(0, 'corp'), (4, 'corp')], rows, raw)
        book.mix([(4, 'runner')], rows[:1], raw[:1])
        with self.assertRaises(ValueError):
            book.retry([4])
        book.seal()
        for subset in [[4, 0], [4]]:
            replay = book.retry(subset)
            with self.assertRaises(ValueError):
                replay([(-1, 'corp')], rows[:1], raw[:1])
            seats = [(0, 'runner'), (0, 'corp')]
            np.testing.assert_array_equal(replay(seats, rows, raw[::-1]), [.5, first[1]])
            np.testing.assert_array_equal(replay(seats, rows, raw[::-1]), raw[::-1])
        with self.assertRaises(ValueError):
            book.retry([1])
        with self.assertRaises(ValueError):
            book.mix([(0, 'corp')], rows[:1], raw[:1])

    def test_rejection_does_not_advance_the_tape(self):
        book = DrawBook(11, 11)
        row = menu(1, 2)
        for bad in [-1, np.nan, 1., 2.**-25, [.3]]:
            with self.assertRaises(ValueError):
                book.mix([(0, 'corp')], [row], np.array([bad], np.float32))
        for seats, rows in [([(1, 'corp'), (1, 'runner')], [row]*2),
                            ([(0, 'corp'), (2, 'runner')], [row, row[:-1]])]:
            with self.assertRaises(ValueError):
                book.mix(seats, rows, np.zeros(2, np.float32))
        self.assertEqual(book.seal(), DrawBook(11, 11).seal())


if __name__ == '__main__':
    unittest.main()
