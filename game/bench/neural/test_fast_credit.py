"""CPU checks for E1029's ordinary compact seat recurrence and both byte streams."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _record
import fast_credit
from native import _prepare_credit, _hash_behavior


class Ordinary(unittest.TestCase):
    def histories(self, record):
        rng = np.random.default_rng(1029)
        pending = {}
        # Corp always has one option in game 0. Alternate forced and
        # voluntary transitions for the other seats. Vary frame order.
        schedule = {(0, 'corp'): 197, (0, 'runner'): 12, (1, 'corp'): 1, (1, 'runner'): 161}
        for i in range(max(schedule.values())):
            keys = [k for k, n in schedule.items() if i < n]
            rng.shuffle(keys)
            legal = [1 if k == (0, 'corp') or i%3 == 2 else int(rng.integers(2, 17)) for k in keys]
            width = max(legal)
            rows = [np.array([1, m, -1, 0, k[0], i], dtype='<i2') for m, k in zip(legal, keys, strict=True)]
            output = rng.uniform(-1., 1., (len(keys), width+193)).astype('<f4')
            moves = [int(rng.integers(m)) for m in legal]
            record(pending, keys, rows, moves, output, width, False)
        results = [dict(i=0, winner='runner'), dict(i=1, winner='corp')]
        for (i, seat), rows in pending.items():
            self.assertEqual(rows.job, i)
            rows[-1][0][3] = 1 if results[i]['winner'] == seat else -1
        return results, [pending[k] for k in sorted(pending)]

    def test_exact_behavior_credit_and_rollout(self):
        results, baseline = self.histories(_record)
        _, trial = self.histories(fast_credit.record)
        reference = _prepare_credit(results, baseline, 2, False, None)
        actual = fast_credit.prepare(results, trial, 2, False, None)
        self.assertEqual(reference[4:], actual[4:])
        self.assertEqual(actual[1], [])
        self.assertEqual(actual[2].digest(), reference[2].digest())
        self.assertEqual(actual[3].digest(), reference[3].digest())
        self.assertEqual(actual[3].digest(), _hash_behavior(actual[0], {}).digest())
        for seq, expected, original in zip(actual[0], reference[0], trial, strict=True):
            self.assertEqual(seq.result, expected.result)
            self.assertEqual(seq.returns.tobytes(), expected.returns.tobytes())
            self.assertEqual(seq.advantages.tobytes(), expected.advantages.tobytes())
            for row, sample, source in zip(seq.rows, seq.behavior, original, strict=True):
                self.assertIs(row, source[0])
                self.assertIs(sample[2], source[3])
                self.assertIs(type(sample[0]), float)
                self.assertIs(type(sample[1]), float)
        self.assertTrue((actual[0][0].returns == -1).all())

    def test_rejects_other_objectives_wrong_menu_or_unsettled_game(self):
        results, trial = self.histories(fast_credit.record)
        for uncertainty, pump in ((True, None), (False, {})):
            with self.assertRaises(ValueError):
                fast_credit.prepare(results, trial, 2, uncertainty, pump)
        trial[1][-1][0][3] = 0
        with self.assertRaises(ValueError):
            fast_credit.prepare(results, trial, 2, False, None)
        scores = np.zeros((1, 195), dtype=np.float32)
        for move in (-1, 1):
            with self.assertRaises(ValueError):
                fast_credit.record({}, [(0, 'runner')], [np.array([1, 1, -1, 0])], [move], scores, 2, False)


if __name__ == '__main__':
    unittest.main()
