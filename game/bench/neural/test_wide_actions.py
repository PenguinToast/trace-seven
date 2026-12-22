"""The wide-menu fallback can split independent rows only."""
from itertools import product
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wide_actions import forward, tiles


class Independent(torch.nn.Module):
    def forward(self, state, board, actions, hidden):
        q = (actions[:, :, 0]+state[:, :1]).float().masked_fill(actions[:, :, 1] == 0, -torch.inf)
        return q, q.max(1).values, board.float(), hidden+state


class WideActions(unittest.TestCase):
    def test_contiguous_partition(self):
        for n in range(1, 7):
            for counts in product((1, 2, 7, 8, 17), repeat=n):
                parts = tiles(counts, 16)
                self.assertEqual([i for t in parts for i in range(t.start, t.stop)], list(range(n)))
                for t in parts:
                    self.assertEqual(t.width, max(counts[t.start:t.stop]))
                    self.assertTrue(t.area <= 16 or (t.stop == t.start+1 and t.width > 16))
                if n*max(counts) <= 16:
                    self.assertEqual(len(parts), 1)

    @torch.inference_mode()
    def test_order_masks_and_state(self):
        counts = [1, 2, 8, 1, 1, 3]
        state = torch.arange(6).view(6, 1)
        actions = torch.zeros(6, 8, 2)
        for i, n in enumerate(counts):
            actions[i, :n, 0] = torch.arange(n)
            actions[i, :n, 1] = 1
        inputs = state, state.unsqueeze(-1), actions, state.float()
        model = Independent().eval()
        actual = forward(model, inputs, counts, limit=12)
        for a, b in zip(actual, model(*inputs), strict=True):
            self.assertTrue(torch.equal(a, b))
        with self.assertRaises(RuntimeError):
            forward(model, inputs, [1, 1, 8, 1, 1, 3], limit=12)

    def test_failed_frame(self):
        widths = [28]*131+[251]+[47]*116
        parts = tiles(widths)
        self.assertEqual([p.area for p in parts], [3668, 251, 5452])


if __name__ == '__main__':
    unittest.main()
