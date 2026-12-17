import sys
from pathlib import Path
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rd_probe import repeats


class RepeatTest(unittest.TestCase):
    def test_only_basic_rd_after_success_with_known_top_and_empty_root(self):
        state = torch.zeros(10, 48, dtype=torch.int32)
        board = torch.zeros(10, 4, 32, dtype=torch.int32)
        actions = torch.zeros(10, 5, 36, dtype=torch.int32)
        state[:, [0, 1, 3, 30]] = torch.tensor([1, 1, 2, 1], dtype=torch.int32)
        board[:, 0, 1] = 14
        board[:, 0, 11] = 1
        board[:, 1, 1] = 14
        board[:, 1, 10] = 1
        board[:, 2, 0] = 1
        board[:, 2, 1] = 19
        board[:, 2, 3] = 1
        actions[:, :4, 1] = 3
        actions[:, 2, 1] = 4
        actions[:, :3, 3] = torch.tensor([1, 2, 1])
        state[1, 0] = 0  # Corp sees its own remembered information
        state[2, 30] = 0
        state[3, 24] = 1
        board[4, 0, 4] = 1
        board[5, 2, 3] = 2  # only second card is known
        board[6, 2, 1] = 20  # in HQ
        board[7, 2, 0] = 2  # known agenda
        board[8, 2, 0] = 0
        board[9, 2, 1] = 1  # only in the registration
        table = torch.tensor([False, True, False])
        self.assertEqual(repeats(state, board, actions, table).nonzero().tolist(), [[0, 0]])


if __name__ == '__main__':
    unittest.main()
