"""The speculative CPU path must leave the original PPO evidence unchanged."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from credit_bench import threaded
from native import _prepare_credit


def sample():
    results = [dict(i=i, winner=winner, forced_passes=i, steps=10+i)
               for i, winner in enumerate(('runner', 'corp'))]
    histories = []
    for i, game in enumerate(results):
        for seat, name in enumerate(('corp', 'runner')):
            history = []
            for step, a in enumerate((1, 4, 1, 1, 2)):
                b = 48+step
                row = np.arange(52+33*b+36*a, dtype='<i2')
                row[:5] = b, a, a-1, 0, seat
                row[-b:] = -1
                state = np.full(384, .1*i - seat + step, np.float32)[::2]
                history.append((row, -.3*step, (.5*seat-.2*i+step*.1), state))
            history[-1][0][3] = 1 if game['winner'] == name else -1
            histories.append(history)
    return results, histories


class CreditTest(unittest.TestCase):
    def compare(self, results, histories):
        reference = _prepare_credit(results, histories, 2, False, None)
        candidate = threaded(results, histories, 2)
        self.assertEqual(reference[1], candidate[1])
        self.assertEqual(reference[4:], candidate[4:])
        self.assertEqual(candidate[4], 8)
        for i in (2, 3):
            self.assertEqual(reference[i].digest(), candidate[i].digest())
        for old, new in zip(reference[0], candidate[0], strict=True):
            self.assertEqual(old.result, new.result)
            self.assertEqual(old.returns.tobytes(), new.returns.tobytes())
            self.assertEqual(old.advantages.tobytes(), new.advantages.tobytes())
            for u, v in zip(old.rows, new.rows, strict=True):
                self.assertIs(u, v)
            for u, v in zip(old.behavior, new.behavior, strict=True):
                self.assertEqual(u[:2], v[:2])
                self.assertIs(u[2], v[2])
        return candidate[2].digest(), candidate[3].digest()

    def test_forced_rows_both_seats_and_repaired_game(self):
        results, histories = sample()
        before = self.compare(results, histories)
        # A disputed outcome invalidates both digests and both histories.
        results[0]['winner'] = 'corp'
        histories[:2] = sample()[1][:2]
        for seat in histories[:2]:
            seat[-1][0][3] *= -1
        after = self.compare(results, histories)
        self.assertNotEqual(before[0], after[0])
        self.assertNotEqual(before[1], after[1])

    def test_reject_invalid_trajectories_and_extended_modes(self):
        results, histories = sample()
        with self.assertRaises(RuntimeError):
            threaded(results, histories[:-1], 2)
        histories[0][0] += ('menu',)
        with self.assertRaises(ValueError):
            threaded(results, histories, 2)

    def test_failure_in_background_digest_propagates(self):
        results, histories = sample()
        results[0]['unserializable'] = object()
        with self.assertRaises(TypeError):
            threaded(results, histories, 2)


if __name__ == '__main__':
    unittest.main()
