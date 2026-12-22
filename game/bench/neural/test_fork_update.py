"""Check chronology, history identity and changing device IDs of paired PPO."""
from dataclasses import replace
from types import SimpleNamespace
import unittest

import numpy as np
import torch

from fork_surrogate import Fork
from fork_update import make_update, stage
import learning


def history(n, result):
    rows, behavior = [], []
    for i in range(n):
        row = np.zeros(52, np.int16)
        row[:3] = 1, 2, 1
        row[4:9] = 1, 1, i+1, 2, 0
        row[18] = 1
        rows.append(row)
        behavior.append((-.25, i/32, np.zeros(192, np.float32)))
    seq = learning.Sequence(rows, result, behavior)
    learning.credit(seq, .8, .95)
    return seq


class ForkUpdateTest(unittest.TestCase):
    def setUp(self):
        self.a, self.b = history(17, 1), history(3, -1)
        self.pair = Fork(1, 0, .75, (-.25, -1.5))

    def test_change_live_ids_without_reusing_capture_order_or_tail_targets(self):
        a, b = self.a, self.b
        selected = [(b, 0, self.pair, .5), (a, 16, self.pair, -.25)]
        data = stage([a, b], selected)
        self.assertEqual(data.rows.shape, (20, 7))
        # a's final step uses the terminal. b's opening bootstraps two rounds later.
        self.assertEqual(data.rows[16, 5:].tolist(), [.5, -.75])
        self.assertEqual(data.rows[17, 5:].tolist(), [.0625, .5])
        cache = SimpleNamespace(sequences=[a, b], length=16, targets=torch.zeros(20, 4),
                                rows=torch.tensor([list(range(16)), [16]*16, [17, 18]+[19]*14]),
                                valid=torch.arange(16) < torch.tensor([[16], [1], [3]]))
        batch = SimpleNamespace(cache=cache, ids=torch.tensor([1, 0]))
        first = data.gather(batch)
        torch.testing.assert_close(first, data.host([(a, 16), (a, 0)]))
        self.assertEqual(first[1:].count_nonzero().item(), 0)
        batch.ids.copy_(torch.tensor([2, 1]))
        torch.testing.assert_close(data.gather(batch), data.host([(b, 0), (a, 16)]))
        cache.sequences = [b, a]
        with self.assertRaises(ValueError):
            data.gather(batch)

    def test_single_control_uses_identical_mask_and_live_advantage_only(self):
        one = self.a, 0, self.pair
        data = stage([self.a], [(*one, None)], single_only=True)
        paired = stage([self.a], [(*one, .875)])
        torch.testing.assert_close(data.rows[:, [0, 5]], paired.rows[:, [0, 5]], atol=0, rtol=0)
        self.assertFalse(data.rows[:, [1, 2, 3, 4, 6]].count_nonzero())
        self.assertTrue(callable(make_update(data, 'single')))
        with self.assertRaisesRegex(ValueError, 'single-action'):
            make_update(data, 'paired')
        with self.assertRaisesRegex(ValueError, 'coverage'):
            stage([self.a], [(*one, .875)], single_only=True)
        with self.assertRaisesRegex(ValueError, 'coverage'):
            stage([self.a], [(*one, None)])

    def test_reject_stale_or_invalid_evidence_before_learning(self):
        a, pair = self.a, self.pair
        one = (a, 0, pair, .5)
        for invalid in ([one, one], [(self.b, 0, pair, .5)], [(a, -1, pair, .5)],
                        [(a, 0, replace(pair, live=0, extra=1), .5)],
                        [(a, 0, replace(pair, extra=2), .5)],
                        [(a, 0, replace(pair, old=(-.5, -1.5)), .5)],
                        [(a, 0, pair, float('nan'))]):
            with self.assertRaises(ValueError):
                stage([a], invalid)
        with self.assertRaises(ValueError):
            stage([a, a], [])
        data = stage([a], [])
        self.assertIs(make_update(data, 'ordinary'), learning.update)
        with self.assertRaises(ValueError):
            make_update(data, 'unknown')
        with self.assertRaises(ValueError):
            data.host([(self.b, 0)])
        a.advantages = None
        with self.assertRaises(ValueError):
            stage([a], [])


if __name__ == '__main__':
    unittest.main()
