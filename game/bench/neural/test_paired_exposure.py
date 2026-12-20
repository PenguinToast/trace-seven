"""Pairing invariants across partial chunks and PPO passes."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from paired_exposure import exposure, starts, summary


class PairingTest(unittest.TestCase):
    def test_full_chunks_disjoint_with_odd_and_partial_tails(self):
        self.assertEqual(starts(iter([64]*5 + [27])), frozenset({0, 2}))
        self.assertEqual(starts([64, 64, 64, 63, 64, 64]), frozenset({0, 4}))
        self.assertEqual(starts([4, 2, 4, 4, 3, 4], full=4), frozenset({2}))

    def test_no_carry_between_passes_or_across_partial_chunks(self):
        for sizes in ([], [64], [64], [64, 21, 64], [1, 1]):
            self.assertEqual(starts(sizes), frozenset())
        self.assertIsInstance(starts([64, 64]), frozenset)

    def test_invalid_shapes_fail_closed(self):
        for size in (0, -1, 1.2, True, 65):
            with self.assertRaises(ValueError):
                starts([64, 64, size])
        with self.assertRaises(ValueError):
            starts([], full=0)

    def test_equal_gradient_weights_differ_from_pooled_choices(self):
        # Both seats have 16 steps per block. Half the Runner steps are forced.
        groups = []
        for seat in (0, 1)*3:
            rows = [(1, 1 if seat and i >= 8 else 2, -1, 0, seat) for i in range(16)]
            groups.append([(SimpleNamespace(rows=rows, game=j), 0) for j in range(64)])
        n = 6*64*16
        ref = dict(steps=n, choices=3*n//4, padding={
            'steps': dict(live=n, allocated=n), 'board': dict(live=n, allocated=n),
            'actions': dict(live=7*n//4, allocated=2*n)})
        before, pairs, tails, _ = exposure(groups, ref)
        self.assertEqual((summary(before)['one_seat'], summary(pairs)['one_seat'], tails), (6, 0, 0))
        self.assertAlmostEqual(summary(pairs)['pooled_choices_rms_pp'], 0.)
        self.assertAlmostEqual(summary(pairs)['equal_chunks_rms_pp'], 100/6)


if __name__ == '__main__':
    unittest.main()
