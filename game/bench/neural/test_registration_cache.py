"""Safety and parity of the standalone frozen-registration experiment."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import Policy
from registration_cache import RegistrationCache, differences


class RegistrationTest(unittest.TestCase):
    def setUp(self):
        spec = dict(version=2, profile='manual-compact-6-pass', dimensions=dict(board=32, actions=36),
                    cardIds=['palisade', 'sure_gamble'])
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(7)
            self.net = Policy(spec, width=32, depth=3, mechanics=True).eval()
            hidden = torch.randn(3, 32)
        state = torch.zeros(3, 48, dtype=torch.int32)
        state[1, 0] = 1
        board = torch.zeros(3, 18, 32, dtype=torch.int32)
        # Both zones, all copy counts, first/last designs and one whole pad lane.
        keys = [(i, z, k) for i in (1, 2) for z in (1, 2) for k in (1, 2, 3)]
        board[:2, :12, [0, 1, 4]] = torch.tensor([keys, keys[::-1]], dtype=board.dtype)
        board[:2, 12:16, 1] = torch.tensor([14, 15, 17, 22])
        board[:2, 15, 3] = 4
        # The very first live slot receives two messages, and one sender
        # contributes on both channels. Links remain one-based and absolute.
        board[:2, 13, 21] = 13
        board[:2, 14, 20:22] = torch.tensor([14, 13])
        moves = torch.zeros(3, 5, 36, dtype=torch.int32)
        moves[:, 0, 1] = 1
        moves[:2, 1:3, 1:4] = torch.tensor([[4, 1, 15], [6, 13, 12]])
        self.inputs = state, board, moves, hidden

    @torch.inference_mode()
    def test_exact_recurrent_and_pointer_outputs_with_tail_and_padding(self):
        before = {k: v.clone() for k, v in self.net.state_dict().items()}
        for join in ('cat', 'out'):
            with self.subTest(join=join):
                cache = RegistrationCache(self.net, 12, join)
                a = b = self.inputs[-1]
                for _ in range(3):
                    dense = self.net(*self.inputs[:3], a, compute_belief=False)
                    reused = cache(*self.inputs[:3], b, lanes=2)
                    self.assertEqual(differences(dense, reused), dict(logits=0., value=0., history=0.))
                    a, b = dense[-1], reused[-1]
                    if join == 'out':
                        cache.scratch.fill_(torch.nan)
        self.assertTrue(all(torch.equal(before[k], v) for k, v in self.net.state_dict().items()))

    @torch.inference_mode()
    def test_reject_noncanonical_and_linked_rows(self):
        cache = RegistrationCache(self.net, 12)
        state, board, moves, hidden = self.inputs
        for lane, row, column, value in ((0, 1, 0, 3), (0, 0, 1, 3), (0, 2, 4, 4),
                                         (0, 3, 4, 0), (1, 4, 20, 13), (0, 5, 31, 1),
                                         (0, 14, 21, 12), (1, 13, 20, 1), (2, 0, 1, 1)):
            changed = board.clone()
            changed[lane, row, column] = value
            with self.subTest(row=row, column=column), self.assertRaises(ValueError):
                cache(state, changed, moves, hidden, lanes=2)

    def test_stale_weights_and_training_rejected(self):
        with torch.inference_mode():
            cache = RegistrationCache(self.net, 12)
            self.net.blocks[2].kv.bias.add_(.5)
            with self.assertRaisesRegex(ValueError, 'Stale'):
                cache(*self.inputs, lanes=2)
            cache.refresh()
            result = cache(*self.inputs, lanes=2)
            self.assertFalse(any(differences(self.net(*self.inputs), result).values()))
            self.net.train()
            with self.assertRaises(ValueError):
                cache.refresh()
        with self.assertRaises(ValueError):
            cache(*self.inputs, lanes=2)

    def test_numerical_gate_rejects_mask_changes_and_nonfinite_values(self):
        expected = (torch.tensor([[1., -torch.inf]]), torch.zeros(1), None, torch.zeros(1, 32))
        for invalid in (torch.tensor([[1., 0.]]), torch.tensor([[torch.nan, -torch.inf]])):
            with self.assertRaises(ValueError):
                differences(expected, (invalid, *expected[1:]))
