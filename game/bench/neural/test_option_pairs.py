"""Match the first changed main against both game histories."""
from copy import deepcopy
from itertools import product
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_pairs import compare, _paired95


def game(diff=None, runner=False, second=2):
    tape = [0]*9
    if diff is not None:
        tape[diff] = 1
    return dict(trace=tape, steps=13, winner='runner' if runner else 'corp',
                digest=('a' if diff is None else 'b')*64,
                mains=[[1, tape[1], 2, 2, 2, True], [3, tape[3], 2, 2, 2, False],
                       [5, tape[5], 3, 2, second, False], [6, tape[6], 3, 2, second, False],
                       [8, tape[8], 6, 3, 3, True]])


class PairedGames(unittest.TestCase):
    def test_every_game_including_outside_main_and_no_change(self):
        a = [game(), game(runner=True), game(), game(), game()]
        b = [game(8), game(3), game(6, True), game(4, True), game()]
        # Histories need no longer match once the chosen moves differ.
        b[1]['mains'] = b[1]['mains'][:2]
        result = compare(a, b)
        self.assertEqual([result[k] for k in ('first', 'later', 'next', 'anomalous', 'unchanged')], [1]*5)
        self.assertEqual(result['anomalous_indices'], [3])
        self.assertEqual((result['games'], result['a_wins'], result['b_wins']), (5, 1, 2))
        self.assertEqual((result['a_only'], result['b_only'], result['pp']), (1, 2, -20.))
        self.assertEqual(result['paired95_pp'], _paired95(5, 1, 2))

    def test_redraw_requires_changed_code_on_second_turn(self):
        draws = [game(6, True, 1), game(second=1), game(5), game(1), game(8, second=1)]
        result = compare([game()]*5, draws, redraw=True)
        self.assertEqual(result['next'], 1)
        self.assertEqual(result['unchanged'], 1)
        self.assertEqual(result['anomalous_indices'], [2, 3, 4])
        self.assertEqual(result['pp'], -20.)
        with self.assertRaisesRegex(ValueError, 'held code'):
            compare([game(second=0)], [game()], redraw=True)
        changed = game(5, second=1)
        for row in changed['mains'][:4]:
            row[3] = 0
            if row[2] == 2:
                row[4] = 0
        with self.assertRaisesRegex(ValueError, 'opening plan'):
            compare([game()], [changed], redraw=True)

    def test_unpaired_or_corrupt_evidence(self):
        a = game()
        for key, bad in [('steps', 15), ('winner', 'runner'), ('digest', 'c'*64),
                         ('trace', a['trace'] + [0])]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                compare([a], [dict(a, **{key: bad})])
        for row, column, bad in [(0, 0, 0), (1, 1, 3), (4, 2, 7), (1, 5, True), (3, 4, 0)]:
            b = deepcopy(a)
            b['mains'][row][column] = bad
            with self.subTest(row=row, col=column), self.assertRaises(ValueError):
                compare([a], [b])
        for b in ([], [a, a]):
            with self.assertRaises(ValueError):
                compare([a], b)

    def test_interval_matches_enumerated_paired_resamples(self):
        draws = (-1, 0, 0, 1, 1)
        totals = sorted(map(sum, product(draws, repeat=5)))
        self.assertEqual(_paired95(5, 2, 1), [20*totals[78], 20*totals[-79]])
        self.assertEqual(_paired95(5, 0, 0), [0., 0.])
        self.assertEqual(_paired95(5, 0, 5), [-100., -100.])


if __name__ == '__main__':
    unittest.main()
