"""The foil changes only an opponent registration, without outcome-based matching."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from registration_capture import assignment, swap
from registration_report import analyze, cluster, transfer


def deck(i, side='runner'):
    return dict(side=side, format='standard', identity=side+'-id', cards={i: 2})


def opening(seat, corp, runner):
    row = np.zeros(52+3*33+2*36, dtype=np.int16)
    row[:5] = [3, 2, -1, 0, seat]
    row[-3:] = -1
    board = row[52:52+3*32].reshape(3, 32)
    board[:, 0] = [corp, runner, 91]
    board[:, 1] = [1, 2, 4]
    board[:, 4] = [2, 2, 1]
    return row


class Registration(unittest.TestCase):
    def test_cycle_preserves_frequencies_and_holds_unmatched_groups_fixed(self):
        pairs = [[deck(0, 'corp'), deck(i)] for i in range(10)]
        pairs[-1][1]['format'] = 'open'
        keys = assignment(pairs, 0, 2)
        self.assertEqual(keys, assignment(pairs, 0, 2))
        self.assertEqual(sorted(keys), list(range(10)))
        self.assertEqual([i for i, j in enumerate(keys) if i == j], [9])

    def test_donor_contributes_no_state_history_actions_or_private_words(self):
        for seat in (0, 1):
            actual = opening(seat, 1, 2)
            other = opening(seat, 3, 4)
            other[12], other[116], other[150], other[-1] = 5, 6, 7, 8
            side = ('runner', 'corp')[seat]
            changed, n = swap(actual, other, seat, deck(2-seat, side), deck(4-seat, side))
            self.assertEqual(n, 2)
            self.assertEqual(np.flatnonzero(actual != changed).tolist(), [84-32*seat])
            self.assertEqual(changed[84-32*seat], 4-seat)
            with self.assertRaisesRegex(ValueError, 'Incompatible'):
                swap(actual, other, seat, deck(2-seat, side), dict(deck(4-seat, side), identity='wrong'))

    def test_correct_list_beats_opposite_and_identical_slots_are_excluded(self):
        data = np.zeros((4, 6, 3, 6))
        data[:, :, :2, :3] = [4, 1, 1]
        stats = analyze(data)
        self.assertEqual(stats['n'], 48)
        self.assertEqual(stats['actual_gain']['interval'], [1, 1])
        self.assertEqual(stats['half_mix_gain']['mean'], -.25)
        # Only B's training labels change. The test on B keeps its original weight.
        data[2:, :3, :2, 1] = 0
        held = transfer(data)
        self.assertEqual(held['weight_for_a_b'], [0, 1])
        self.assertEqual(held['mix_gain']['interval'], [-.5, -.5])
        data[:, 1, :, 0] = 0
        with self.assertRaisesRegex(ValueError, 'Missing registration'):
            analyze(data)

    def test_bootstrap_clusters_lanes_and_weights_by_eligible_count(self):
        scores = np.zeros((4, 2, 8))
        scores[:, 0] = 1
        eligible = np.ones_like(scores, dtype=bool)
        eligible[:, 1, 2:] = False
        stats = cluster(scores, eligible)
        self.assertEqual(stats['mean'], .8)
        self.assertEqual(stats['interval'], [0, 1])


if __name__ == '__main__':
    unittest.main()
