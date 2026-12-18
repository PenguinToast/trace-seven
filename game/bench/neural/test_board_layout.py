"""Packed PPO boards must preserve every dense slot, link and repeated tail."""
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence
from resident import Resident, Schedule
from test_belief_loss import SPEC


def trajectory(boards, side=0):
    rows = []
    for pieces in boards:
        n = len(pieces)
        row = np.zeros(52 + 33*n + 36, dtype=np.int16)
        row[:5] = n, 1, 0, 0, side
        row[52:52+32*n] = np.asarray(pieces).ravel()
        row[52+32*n:56+32*n] = 0, 1, 1, n
        row[-n:] = -1
        rows.append(row)
    saved = [(0., 0., np.zeros(16, dtype=np.float32))] * len(rows)
    return Sequence(rows, 1, saved, np.zeros(len(rows)), np.zeros(len(rows)))


def sample():
    left, right, root, server, child = np.zeros((5, 32), dtype=np.int16)
    left[1], right[1], right[3] = 7, 7, 1
    root[1], server[1], child[1] = 16, 14, 17
    child[20:22] = 3, 4
    # Root in the last slot has identical fields but no incoming link.
    corp = trajectory([[left, right, root, server, child, root],
                       [right, left, root, server, child, root],
                       [left, root], [left, left]])
    other = child.copy()
    other[20:22] = 1, 2
    runner = trajectory([[root, server, other]], 1)
    return [corp, runner], [(runner, 0), (corp, 3), (corp, 0)]


class LayoutTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)

    def check_layout(self, cache, blocks):
        (_, board, _), *_ = cache.gather(blocks, cache.length, False)
        packed, inverse = cache.board_layout(blocks, board.shape[1])
        self.assertEqual((packed.dtype, inverse.dtype), (torch.int32, torch.long))
        self.assertEqual((packed.shape[0], packed.shape[2]), (1, 32))
        self.assertFalse(packed[0, 0].any())
        self.assertTrue((packed[0, 1:, 1] != 0).all())
        self.assertEqual(inverse.shape, (board.shape[0]*board.shape[1],))
        dense = packed[0].index_select(0, inverse).view_as(board)
        restored = inverse.view(board.shape[:2])
        self.assertTrue(torch.equal(restored == 0, board[:, :, 1] == 0))
        for col in (20, 21):
            links = board[:, :, col].long()
            target = restored.gather(1, (links - 1).clamp_min(0))
            self.assertTrue(torch.equal(dense[:, :, col], torch.where(links > 0, target + 1, 0)))
        dense[:, :, 20:22] = board[:, :, 20:22]
        self.assertTrue(torch.equal(dense, board))
        return restored, packed.size(1)

    def test_shuffled_blocks_preserve_positions_multiplicity_inboxes_and_dense_gather(self):
        seats, blocks = sample()
        cache = Resident(seats, SPEC, 3, 'cpu', beliefs=False, share_board=True)
        reference = Resident(seats, SPEC, 3, 'cpu', beliefs=False)
        self.assertIsNone(reference.board_layout(blocks, 6))
        self.assertEqual((cache.board_rows_live, cache.board_rows_unique), (19, 13))
        self.assertEqual(cache.board_rows_projected, 0)
        for batch in (blocks, blocks[::-1]):
            ids, width = self.check_layout(cache, batch)
            self.assertEqual(width, 14)
            torch.testing.assert_close(cache.gather(batch, 3, False), reference.gather(batch, 3, False),
                                       rtol=0, atol=0)
            runner, tail, main = (ids[batch.index(block)*3:batch.index(block)*3+3] for block in blocks)
            self.assertTrue(torch.equal(runner[0], runner[2]))
            self.assertEqual(tail[:, :2].unique().numel(), 1)
            self.assertNotEqual(tail[0, 0], main[0, 0])
            self.assertEqual(main[0, 0], main[1, 1])
            self.assertNotEqual(main[0, 0], main[1, 0])
            self.assertEqual(main[:2, 2:5].unique().numel(), 6)
            self.assertNotEqual(main[0, 2], main[0, 5])
            self.assertEqual(main[0, 5], main[2, 1])
        self.assertEqual(cache.board_rows_projected, 28)

    def test_packed_link_addresses_can_exceed_signed_wire_range(self):
        wide = np.zeros((257, 32), dtype=np.int16)
        wide[:, 1], wide[:, 21] = 16, 257
        seq = trajectory([wide]*128)
        cache = Resident([seq], SPEC, 2, 'cpu', beliefs=False, share_board=True)
        blocks = [(seq, i) for i in range(126, -1, -2)]
        restored, width = self.check_layout(cache, blocks)
        self.assertEqual(width, 1 + 257*128)
        self.assertEqual(int(restored[-1, -1]), width-1)

    def test_invalid_local_links_and_incompatible_training_modes_are_rejected(self):
        seats, blocks = sample()
        for options in ({}, dict(beliefs=False, share_registration=True)):
            with self.assertRaisesRegex(ValueError, 'Board sharing'):
                Resident(seats, SPEC, 3, 'cpu', share_board=True, **options)
        cache = Resident(seats, SPEC, 3, 'cpu', share_board=True, beliefs=False)
        with self.assertRaisesRegex(ValueError, 'ordinary Resident'):
            Schedule(cache, [blocks])
        with self.assertRaisesRegex(ValueError, 'width'):
            cache.board_layout(blocks, 5)
        for bad in (-1, 7):
            seats[0].rows[0][52+20] = bad
            with self.assertRaisesRegex(ValueError, 'pointer leaves'):
                Resident(seats, SPEC, 3, 'cpu', share_board=True, beliefs=False)

    def test_bad_library_path_never_falls_back_or_affects_dense_staging(self):
        seats, _ = sample()
        with patch.dict(os.environ, TRACE7_BOARD_LIBRARY=''):
            Resident(seats, SPEC, 3, 'cpu', beliefs=False)
            with self.assertRaisesRegex(ValueError, 'TRACE7_BOARD_LIBRARY'):
                Resident(seats, SPEC, 3, 'cpu', beliefs=False, share_board=True)

    @unittest.skipUnless(os.getenv('TRACE7_BOARD_LIBRARY'), 'Requires explicit local board_pack cdylib')
    def test_native_matches_all_numpy_indices_on_randomized_linked_boards(self):
        rng = np.random.default_rng(51)
        palette = rng.integers(-12, 13, (19, 32), dtype=np.int16)
        palette[:, 0] = 0
        palette[:, 1] = 16
        palette[:, 20:22] = 0
        seats = []
        for seat in range(12):
            boards = []
            for _ in range(rng.integers(1, 37)):
                n = rng.integers(1, 128)
                pieces = palette[rng.integers(len(palette), size=n)]
                for col in (20, 21):
                    linked = rng.random(n) < .2
                    pieces[linked, col] = rng.integers(1, n+1, size=linked.sum())
                boards.append(pieces)
            seats.append(trajectory(boards, seat % 2))
        with patch.dict(os.environ):
            del os.environ['TRACE7_BOARD_LIBRARY']
            ref = Resident(seats, SPEC, 16, 'cpu', beliefs=False, share_board=True)
        got = Resident(seats, SPEC, 16, 'cpu', beliefs=False, share_board=True)
        np.testing.assert_array_equal(ref._layout.bounds, got._layout.bounds)
        self.assertTrue(torch.equal(ref._layout.sources, got._layout.sources))
        self.assertTrue(torch.equal(ref._layout.inverse, got._layout.inverse))
        chunks = [(s, i) for s in seats for i in range(0, len(s.rows), 16)]
        rng.shuffle(chunks)
        self.check_layout(got, chunks)


if __name__ == '__main__':
    unittest.main()
