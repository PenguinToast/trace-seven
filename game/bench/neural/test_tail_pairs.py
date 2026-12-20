"""A paired packet changes the dispatch clock, never the per-game transcript."""
from pathlib import Path
from struct import pack
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tail_pairs as trial


def row(i, turn, side='corp', actions=1, move=0):
    return dict(i=i, turn=turn, side=side, move=move, pilot='net', row=pack('<hh', 12, actions))


class TailPairs(unittest.TestCase):
    def test_pair_only_after_refill_and_link_memory_only_within_seat(self):
        frames = [[row(2, 0), row(1, 0), row(0, 0)],
                  [row(2, 1), row(1, 1)],
                  [row(2, 2), row(1, 2, 'runner', 4, 2)],
                  [row(2, 3, actions=2), row(1, 3)],
                  [row(2, 4)]]
        self.assertEqual(trial.schedule(frames, 0), frames)
        paired = trial.schedule(frames, 2)
        self.assertEqual([len(b) for b in paired], [3, 4, 2, 1])
        self.assertIs(paired[0], frames[0])
        self.assertEqual(trial.predecessors(paired[1]), [-1, 0, -1, -1])
        self.assertEqual(trial.predecessors(paired[2]), [-1, -1])
        self.assertIs(paired[1][3], frames[2][1])
        trial.check(frames, paired)

    def test_even_a_zero_choice_on_a_voluntary_menu_must_wait_for_inference(self):
        frames = [[row(0, 0, actions=2)], [row(0, 1)], [row(0, 2)], [row(0, 3)]]
        self.assertEqual([len(b) for b in trial.schedule(frames)], [1, 2, 1])
        with self.assertRaisesRegex(ValueError, 'forced'):
            trial.check(frames, [frames[0]+frames[1], *frames[2:]])
        with self.assertRaisesRegex(ValueError, 'forced'):
            trial.check(frames, [frames[0], frames[1]+frames[2]+frames[3]])
        with self.assertRaisesRegex(ValueError, 'forced'):
            trial.predecessors([row(2, 1), row(1, 0), row(2, 2)])

    def test_omitted_repeated_or_tampered_rows_fail(self):
        frames = [[row(7, 5)], [row(7, 6, actions=3, move=2)]]
        paired = trial.schedule(frames)
        for bad in (frames[:1], frames+frames, frames[::-1]):
            with self.assertRaises(ValueError):
                trial.check(frames, bad)
        for change in (dict(side='runner'), dict(move=1), dict(row=pack('<hh', 11, 3))):
            with self.assertRaises(ValueError):
                trial.check(frames, [[paired[0][0], paired[0][1] | change]])
        with self.assertRaisesRegex(ValueError, 'refill'):
            trial.schedule([[row(7, 0)], [row(8, 0)]])
        with self.assertRaisesRegex(ValueError, 'limit'):
            trial.schedule(frames, 193)


if __name__ == '__main__':
    unittest.main()
