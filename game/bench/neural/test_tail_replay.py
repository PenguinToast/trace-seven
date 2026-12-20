"""Recurrent parity on a mixture of linked, independent and padding rows."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from tail_replay import chained, SLOTS


class ChainedHistory(unittest.TestCase):
    @torch.inference_mode()
    def test_linked_rows_read_their_predecessor_but_only_the_last_commits(self):
        torch.manual_seed(778)
        gru = torch.nn.GRU(8, 8, batch_first=True)
        bank = torch.randn(SLOTS * 2, 8)
        reference = bank[:SLOTS].clone()
        live = [5, 5, 4, 30, 30, 55]
        index = torch.tensor([5, SLOTS+5, 4, 30, SLOTS+30, 55, 0, 0])
        sequence = torch.randn(len(index), 1, 8)
        before = bank[index].unsqueeze(0)
        values, final = chained(gru, sequence, before, index)
        self.assertEqual(len(set(index[:len(live)].tolist())), len(live))
        bank.index_copy_(0, index[:len(live)], final[0, :len(live)])
        for j, slot in enumerate(live):
            prior = reference[slot].view(1, 1, -1)
            torch.testing.assert_close(before[:, j:j+1], prior)
            out, after = gru(sequence[j:j+1], prior)
            torch.testing.assert_close(values[j:j+1], out)
            reference[slot] = after[0, 0]
        torch.testing.assert_close(bank[:SLOTS], reference)


if __name__ == '__main__':
    unittest.main()
