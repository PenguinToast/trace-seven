"""Tests for server membership and private action history in version two."""
import sys
import unittest
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy, batch_rows, schema


class RelationsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        torch.manual_seed(3)
        cls.net = Policy(schema(2), width=32, depth=2)

    def position(self, member, last=1, swapped=False):
        # Two otherwise identical destinations. Only the link supplies
        # information about which of the two contains the known agenda.
        board = np.zeros((4, 32), dtype=np.int16)
        board[:, 1] = [14, 14, 16, 22]
        board[2, 0] = self.net.spec['cardIds'].index('offworld_office') + 1
        board[2, 21] = member
        board[3, 3] = last
        actions = np.zeros((2, 36), dtype=np.int16)
        actions[:, 1] = 3
        actions[:, 3] = [1, 2]
        if swapped:
            board = board[[2, 3, 0, 1]]
            board[0, 21] += 2
            actions[:, 3] += 2
        return np.concatenate([np.array([4, 2, 0, 0], dtype=np.int16), np.zeros(48, dtype=np.int16),
                               board.ravel(), actions.ravel(), np.full(4, -1, dtype=np.int16)])

    def test_destination_follows_members_after_renumbering(self):
        positions = [self.position(1), self.position(2), self.position(1, swapped=True)]
        x = batch_rows(positions, 'cpu', self.net.spec)
        logits, value, _, memory = self.net(*x, hidden=torch.zeros(3, self.net.width))
        self.assertFalse(torch.isclose(*logits[0].unbind()))
        torch.testing.assert_close(logits[0], logits[1].flip(0))
        torch.testing.assert_close(logits[0], logits[2])
        torch.testing.assert_close(value[0], value[2])
        torch.testing.assert_close(memory[0], memory[2])
        logits[0, 0].backward()
        self.assertGreater(self.net.send[0].weight.grad.abs().sum().item(), 0)

    def test_memory_observes_last_choice_but_never_current_answer_or_labels(self):
        first = self.position(1, last=2)
        changed = first.copy()
        changed[2:4], changed[-4:] = [1, -1], 1
        positions = [first, changed, self.position(1, last=3)]
        x = batch_rows(positions, 'cpu', self.net.spec)
        logits, value, belief, memory = self.net(*x, hidden=torch.zeros(3, self.net.width))
        for array in (logits, value, belief, memory):
            torch.testing.assert_close(array[0], array[1])
        self.assertFalse(torch.allclose(memory[0], memory[2]))

    def test_effect_prediction_cannot_feed_back_the_demonstrated_action(self):
        net = Policy(self.net.spec, width=32, depth=2, mechanics=True)
        x = batch_rows([self.position(1), self.position(1)], 'cpu', net.spec)
        outputs = net(*x, hidden=torch.zeros(2, 32), selected=torch.tensor([0, 1]))
        for array in outputs[:4]:
            torch.testing.assert_close(array[0], array[1])
        self.assertFalse(torch.allclose(outputs[4][0], outputs[4][1]))


if __name__ == '__main__':
    unittest.main()
