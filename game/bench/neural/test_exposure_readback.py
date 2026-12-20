"""A persistent effect is measured once per eligible history on identical offers."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from exposure_readback import aggregate, masks


class ExposureTest(unittest.TestCase):
    def test_only_voluntary_runner_main_menus_count(self):
        state = torch.zeros((5, 48), dtype=torch.int32)
        state[:, :2] = 1
        state[:, 3] = 2
        state[1, 0] = 0
        state[2, 24] = 1
        actions = torch.zeros((5, 4, 36), dtype=torch.int32)
        actions[:, :, :2] = torch.tensor([[1, 4], [1, 4], [1, 2], [2, 4]])
        actions[3, 1:] = 0
        found = masks(state, actions, torch.tensor([False, True, False]))
        self.assertEqual(found['low'].sum(1).tolist(), [2, 0, 0, 0, 2])
        self.assertEqual(found['play'].sum(1).tolist(), [3, 0, 0, 0, 3])
        mass = torch.zeros(32*3)
        mass[[16, 17, 48]] = torch.tensor([.125, .375, .75])
        self.assertEqual(aggregate(mass, mass > 0), dict(menus=3, games=2, probability=.5))


if __name__ == '__main__':
    unittest.main()
