from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_graph


class ProjectionRoute(unittest.TestCase):
    def test_equal_isolated_rows_and_rebased_links_across_deals(self):
        board = torch.zeros((2, 4, 32), dtype=torch.int32)
        board[:, :3, 1] = 1
        board[:, 0, 0] = 19
        board[:, 1, 20:22] = 3
        board[1, 2, 0] = 20
        inverse = torch.tensor([0, 1, 2, 6, 0, 3, 4, 6])
        packed = torch.zeros((1, 7, 32), dtype=torch.int32)
        packed[0, :3] = board[0, :3]
        packed[0, 3:5] = board[1, 1:3]
        packed[0, 3, 20:22] = 5
        restore, plan = actor_graph.route(board, packed, inverse)
        out, back = actor_graph.gather(board, restore, plan)
        self.assertTrue(torch.equal(out, packed))
        self.assertTrue(torch.equal(back, inverse))
        self.assertTrue(torch.equal(out[0, back, 0], board[:, :, 0].flatten()))
        self.assertTrue((board[:, 1, 20:22] == 3).all())

    def test_never_read_live_piece_for_padding(self):
        board = torch.zeros((1, 2, 32), dtype=torch.int32)
        board[0, 0, 1] = 1
        with self.assertRaisesRegex(ValueError, 'padding address'):
            actor_graph.route(board, board, torch.tensor([0, 0]))


if __name__ == '__main__':
    unittest.main()
