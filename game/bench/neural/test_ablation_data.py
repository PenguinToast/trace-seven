from pathlib import Path
import random
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ablation_data import balanced_subset
from learning import Sequence, designs


SPEC = dict(dimensions=dict(state=48, board=32, actions=36))


def pair(corp=1, runner=2, identity=3):
    result = []
    for side in (0, 1):
        row = np.zeros(52 + 4*32 + 36 + 4, dtype=np.int16)
        row[0], row[1], row[4] = 4, 1, side
        board = row[52:52+4*32].reshape(4, 32)
        board[:, 0] = [corp, runner, identity, 4]
        board[:, 1] = [1, 2, 3, 4]
        result.append(Sequence([row], 1 - 2*side))
    return result


class SubsetTest(unittest.TestCase):
    def test_preserves_pairs_training_coverage_and_independent_rng(self):
        train = pair(corp=5) + pair(runner=6) + pair(identity=7)
        for _ in range(20):
            train.extend(pair())
        original = list(map(id, train))
        state = random.getstate()
        selected = balanced_subset(train, SPEC, 8, 'trial')
        self.assertEqual(random.getstate(), state)
        self.assertEqual(original, list(map(id, train)))
        self.assertEqual(len(selected), 16)
        self.assertEqual(len(set(map(id, selected))), 16)
        for a, b in zip(selected[::2], selected[1::2]):
            i = original.index(id(a))
            self.assertEqual(i % 2, 0)
            self.assertIs(train[i+1], b)
        self.assertEqual(set().union(*(designs(s, SPEC) for s in selected)), set(range(1, 8)))
        for s in train:
            s.result *= -1
            s.rows[0][-4:] = 1
        self.assertEqual(list(map(id, selected)), list(map(id, balanced_subset(train, SPEC, 8, 'trial'))))
        self.assertNotEqual(set(map(id, selected)), set(map(id, balanced_subset(train, SPEC, 8, 'other'))))

    def test_rejects_insufficient_budgets_and_incomplete_or_mismatched_pairs(self):
        train = pair() + pair(corp=5)
        for count in (0, 1, 3):
            with self.assertRaises(ValueError):
                balanced_subset(train, SPEC, count, 1)
        for invalid in (train[:-1], train[::-1], [train[0], train[3]]):
            with self.assertRaises(ValueError):
                balanced_subset(invalid, SPEC, 1, 1)


if __name__ == '__main__':
    unittest.main()
