"""E1245. Check the turn critic against explicit per-choice weights."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from turn_critic import estimate


def direct(values, turns, main, outcome):
    """Enumerate all future coefficients and their forecast owners."""
    n = len(values)
    first = {}
    for j, flag in enumerate(main):
        if flag:
            first.setdefault(turns[j], j)
    targets = np.zeros((2, n))
    for i in range(n):
        targets[:, i] = .95 ** (n-i-1) * outcome
        owner = None
        for j in range(i+1, n):
            if j in first.values():
                owner = j
            weight = .05 * .95 ** (j-i-1)
            targets[0, i] += weight * values[j]
            targets[1, i] += weight * values[j if owner is None else owner]
    return targets


class TurnCritic(unittest.TestCase):
    def test_whole_blocks_and_partial_remainders(self):
        # Two main menus in turn 1. Turn 2 has none and turn 3 is absent.
        turns = [0, 1, 1, 1, 2, 4, 4, 4, 7, 7]
        main = [False, True, False, True, False, False, True, True, True, False]
        for outcome in (-1, 1):
            # Each basis vector checks one forecast's exact contribution to every row.
            for values in np.eye(len(turns)):
                actual = estimate(values, turns, main, outcome)
                np.testing.assert_allclose(actual, direct(values, turns, main, outcome),
                                           atol=1e-15, rtol=0)
        # At and after the final landmark, only the remaining ordinary tail applies.
        values = np.linspace(-1, 1, len(turns))
        ordinary, candidate = estimate(values, turns, main, 1)
        self.assertFalse(np.array_equal(ordinary, candidate))
        np.testing.assert_array_equal(ordinary[8:], candidate[8:])

    def test_terminal_mass_and_strictly_future_values(self):
        turns = np.repeat([1, 2, 5, 6], 18)
        main = np.arange(len(turns)) % 4 == 1
        values = np.linspace(1, -1, len(turns), dtype=np.float32)
        positive = np.stack(estimate(values, turns, main, 1))
        negative = np.stack(estimate(values, turns, main, -1))
        terminal = .95 ** np.arange(len(turns)-1, -1, -1)
        np.testing.assert_allclose((positive-negative)/2, [terminal, terminal], atol=1e-15, rtol=0)
        for i in (0, 1, 18, 37, 61, 71):
            changed = values.copy()
            changed[:i+1] *= -1
            after = np.stack(estimate(changed, turns, main, 1))
            np.testing.assert_array_equal(positive[:, i:], after[:, i:])

    def test_forced_only_and_no_effect_cases(self):
        for target in estimate([], [], [], -1):
            self.assertEqual(target.shape, (0,))
            self.assertEqual(target.dtype, np.float64)
        for main in ([0, 0, 0], [1, 0, 0], [1, 1, 1]):
            ordinary, candidate = estimate([.5, -.25, .125], [0, 2, 4], main, -1)
            tail = .125 + .95*(-1 - .125)
            self.assertEqual(ordinary.dtype, np.float64)
            self.assertEqual(candidate.dtype, np.float64)
            np.testing.assert_array_equal(ordinary, [-.25 + .95*(tail + .25), tail, -1])
            np.testing.assert_array_equal(candidate, ordinary)

    def test_rejects_misaligned_or_malformed_sequences(self):
        valid = ([.2, -.6], [1, 2], [True, False], -1)
        for index, bad in ((0, [np.nan, 0]), (0, [0, -1.1]), (0, [[.5, .2]]),
                           (1, [2, 1]), (1, [-1, 0]), (1, [0., .5]), (2, [True]),
                           (2, [0, 2]), (3, 0), (3, True)):
            args = list(valid)
            args[index] = bad
            with self.subTest(index=index, bad=bad), self.assertRaises(ValueError):
                estimate(*args)


if __name__ == '__main__':
    unittest.main()
