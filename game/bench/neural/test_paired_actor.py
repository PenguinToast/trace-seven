"""E280 verification, ordering and scope of the frozen advantage correction."""
import hashlib
from types import SimpleNamespace
import unittest

import numpy as np

from paired_actor import adjust, COEFFICIENTS


def sample():
    # Two Corp choices precede any opposing value. The first Runner
    # prompt is forced. Same move indices throughout make swaps invisible
    # if just comparing choices.
    seats = [0, 0, 1, 0, 1, 0]
    menus = [2, 3, 1, 4, 2, 2]
    values = [.1, -.4, .75, .2, -.5, .8]
    digest = hashlib.sha256()
    pair = [SimpleNamespace(rows=[], behavior=[], result=w) for w in (1, -1)]
    tapes = [SimpleNamespace(prior_counts=[], job=0) for _ in pair]
    for i, s in enumerate(seats):
        row = np.array([1, menus[i], -1, 0, s, i, 123], dtype='<i2')
        digest.update(row.nbytes.to_bytes(4, 'little') + row.tobytes() + bytes(4))
        row[2] = 0
        pair[s].rows.append(row)
        pair[s].behavior.append((-.45, values[i], [i]))
        tapes[s].prior_counts.append(len(pair[1-s].rows))
    for s, seq in enumerate(pair):
        seq.rows[-1][3] = seq.result
        seq.returns = np.array([.75] * len(seq.rows))
        seq.advantages = np.full(len(seq.rows), .015, dtype=np.float32)
    return pair, tapes, [[0]*len(seats)], [digest.hexdigest()]


class PairedActor(unittest.TestCase):
    def test_strict_previous_and_forced_observations(self):
        args = sample()
        corp, runner = args[0]
        original = [x.advantages.copy() for x in args[0]]
        previous = [r.copy() for x in args[0] for r in x.rows]
        control = adjust(*args, 'control')
        for a, b in zip(args[0], original):
            np.testing.assert_array_equal(a.advantages, b)
        data = adjust(*args, 'joint')
        self.assertEqual(control['corp']['changed'], 0)
        self.assertEqual(data['corp']['prior'], 2)
        self.assertEqual(data['runner']['prior'], 1)
        self.assertEqual(data['runner']['changed'], 1)
        # t=3 sees the earlier forced +.75 and cannot see the later -.5.
        b, v, g = COEFFICIENTS[0]
        np.testing.assert_allclose(corp.advantages, original[0] - (
            b + v*np.array([.1, -.4, .2, .8]) + g*np.array([0, 0, -.95, -.3])), atol=1e-7)
        b, v, g = COEFFICIENTS[1]
        np.testing.assert_allclose(runner.advantages, original[1] - [0, b-.5*v+.3*g], atol=1e-7)
        for x in args[0]:
            np.testing.assert_array_equal(x.returns, np.full(len(x.rows), .75))
        for a, b in zip(previous, (r for x in args[0] for r in x.rows), strict=True):
            np.testing.assert_array_equal(a, b)

    def test_repeated_moves_cannot_hide_a_valid_but_wrong_order(self):
        pair, tapes, traces, hashes = sample()
        # Swap the first Runner prompt and the second Corp prompt.
        tapes[0].prior_counts[1] = 1
        tapes[1].prior_counts[0] = 1
        with self.assertRaisesRegex(ValueError, 'observations'):
            adjust(pair, tapes, traces, hashes, 'control')

    def test_repaired_games_use_final_pairs_and_validate_before_changes(self):
        # Simulate a repair carrying the same subset-local job as deal zero.
        case = [x+y for x, y in zip(sample(), sample())]
        case[0][3].behavior[0] = (0., -.25, [9])
        before = case[0][0].advantages.copy()
        case[2][1][3] = 1
        with self.assertRaisesRegex(ValueError, 'actions'):
            adjust(*case, 'joint')
        np.testing.assert_array_equal(before, case[0][0].advantages)
        case[2][1][3] = 0
        adjust(*case, 'joint')
        self.assertNotEqual(case[0][0].advantages[2], case[0][2].advantages[2])

    def test_inconsistent_history_rejected(self):
        for counts in ([0, 0, 1, 3], [0, 0, 1, 1], [0, 0, 0, 2], [0, 0, 1]):
            with self.subTest(counts=counts), self.assertRaises(ValueError):
                args = sample()
                args[1][0].prior_counts = counts
                adjust(*args, 'joint')
