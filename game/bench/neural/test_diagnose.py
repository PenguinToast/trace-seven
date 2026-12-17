"""Check that each held-out seat and ablation has its own recurrent history."""
from pathlib import Path
import sys
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from diagnose import diagnose
from learning import Sequence
from model import ACTION, BOARD, STATE


def seat(marker, size):
    rows = []
    for step in range(size):
        row = np.zeros(4 + STATE + 2 * BOARD + 2 * ACTION + 2, dtype=np.int16)
        row[:7] = [2, 2, 0, 0, marker % 2, marker, step]
        row[4+STATE:6+STATE] = [1, 1]
        row[4+STATE+BOARD:6+STATE+BOARD] = [2, 2]
        row[5+STATE+2*BOARD] = 1
        row[5+STATE+2*BOARD+ACTION] = 2
        row[-2:] = -1
        rows.append(row)
    return Sequence(rows, 1)


class Probe(torch.nn.Module):
    width = 1
    device = torch.device('cpu')
    spec = dict(version=1, cardIds=['a', 'b'], dimensions=dict(state=STATE, board=BOARD, actions=ACTION))

    def __init__(self):
        super().__init__()
        self.calls = []

    def forward(self, state, board, actions, hidden):
        # Counting once per visible deck gives the open and blind histories
        # different values from the very first decision.
        n = len(hidden)
        ids = state[:, 1].reshape(n, -1)
        starts = state[:, 2].reshape(n, -1)[:, 0]
        decks = board[:, :, 1].count_nonzero(1).reshape(n, -1)
        self.calls.append(list(zip(ids[:, 0].tolist(), starts.tolist(), decks[:, 0].tolist(), hidden[:, 0].tolist())))
        after = hidden + (ids * decks).sum(1, keepdim=True)
        zeros = torch.zeros(len(state), 2)
        return zeros, zeros[:, 0], zeros, after


class HistoryTest(unittest.TestCase):
    def test_history_follows_seat_across_batches_and_short_tails(self):
        torch.set_num_threads(1)
        # More than one batch at the first step. Different lengths force
        # surviving seats to change batch position at later steps.
        sizes = [1, 17, 16, 33] * 8 + [39]
        validation = [seat(i, size) for i, size in enumerate(sizes, 1)]
        for carry in (False, True):
            net = Probe()
            result = diagnose(net, validation, carry_history=carry)
            self.assertEqual(result['history'], 'carry' if carry else 'reset')
            self.assertEqual(result['block_length'], 16)
            self.assertEqual(sum(r['choices'] for r in result['policy'].values()), sum(sizes))
            if carry:
                for batch in net.calls:
                    self.assertEqual(len(batch), len({row[0] for row in batch}))
            expected = [(i, step, decks, i * step * decks if carry else 0)
                        for i, size in enumerate(sizes, 1)
                        for step in range(0, size, 16) for decks in (1, 2)]
            self.assertCountEqual([entry for batch in net.calls for entry in batch], expected)


if __name__ == '__main__':
    unittest.main()
