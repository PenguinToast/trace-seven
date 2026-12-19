"""CPU checks for the ordered actor's native guard and per-update meter.

Set TRACE7_ACTOR_GUARD to a trusted local build of bench/rust/actor_guard.rs.
"""
import os
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_guard import Guard
from actor_speed import inspect
from queue_guard import Meter


def packed(n, b, a=1):
    shape = n, b, a
    width = 48 + 32*b + 36*a
    host = torch.full((n*(4+width),), -1, dtype=torch.int16)
    # Poison history addresses, state and action slots so an offset mistake
    # fails even if there are no non-null pointers on the board.
    board = host[4*n:].view(n, width)[:, 48:48+32*b].view(n, b, 32)
    board.zero_()
    board[:, :, 1] = 7
    return (host, *shape), board.numpy()


@unittest.skipUnless(os.environ.get('TRACE7_ACTOR_GUARD'), 'Set TRACE7_ACTOR_GUARD to a local cdylib')
class NativeGuard(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.guard = Guard(Path(os.environ['TRACE7_ACTOR_GUARD']))

    def test_null_self_and_independent_rows_and_channels(self):
        inp, board = packed(2, 41, 13)
        board[:, 1:31, 20:22] = 1
        self.assertEqual(self.guard(*inp), (31, 120))
        board[1, 31, 21] = 1
        self.assertEqual(self.guard(*inp), (32, 121))
        board[1, 0, 21] = 2
        self.assertEqual(self.guard(*inp), (31, 122))
        board[1, 0, 21] = 1
        self.assertEqual(self.guard(*inp), (32, 122))
        self.assertEqual(self.guard(*inp), inspect(*inp))

    def test_still_check_invalid_links_after_wide_group(self):
        inp, board = packed(3, 45)
        board[0, :, 20] = 1
        board[2, -1, 1] = 0
        for src, dest in ((0, -1), (0, 46), (0, 45), (44, 1)):
            board[2, src, 21] = dest
            for check in (inspect, self.guard):
                with self.assertRaisesRegex(ValueError, 'Invalid local actor link'):
                    check(*inp)
            board[2, src, 21] = 0
        self.assertEqual(self.guard(*inp), (45, 45))

    def test_shapes_padding_and_unchanged_bytes(self):
        rng = np.random.default_rng(497)
        for slots in [1, 2, 15, 31, 32, 128, 255, 256, 257, 513]:
            inp, board = packed(11, slots, 5)
            for row in board:
                end = int(rng.integers(1, slots+1))
                row[end:, 1] = 0
                row[:end, 20:22] = rng.integers(0, end+1, size=(end, 2))
            before = inp[0].clone()
            self.assertEqual(self.guard(*inp), inspect(*inp))
            self.assertTrue(torch.equal(inp[0], before))

    def test_invalid_layout_cannot_cross_boundary(self):
        (host, n, b, a), _ = packed(2, 8)
        for bad in (host[1:], host.float(), host.reshape(2, -1), host.repeat(2)[::2]):
            with self.assertRaises(ValueError):
                self.guard(bad, n, b, a)
        for count in (0, 1 << 32, -1, True):
            with self.assertRaises(ValueError):
                self.guard(host, count, b, a)


class GuardEvidence(unittest.TestCase):
    def test_same_counts_different_dispatch_and_reset(self):
        meter = Meter('python', inspect)
        a, b = packed(3, 21)[0], packed(4, 31)[0]
        def record(items):
            for item in items:
                meter(*item)
            return meter.finish()
        forward = record([a, b])
        reverse = record([b, a])
        self.assertEqual(forward, record([a, b]))
        self.assertEqual(forward['rows'], 7)
        self.assertEqual(forward['frames'], 2)
        self.assertNotEqual(forward['signature'], reverse['signature'])
        with self.assertRaises(ValueError):
            meter.finish()


if __name__ == '__main__':
    unittest.main()
