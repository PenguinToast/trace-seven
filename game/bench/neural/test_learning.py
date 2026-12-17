"""Checks for the player information boundary and seat-level credit assignment."""
import sys
import unittest
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, credit, preserve_coverage, update
from model import ACTION, BOARD, STATE, Policy, batch_rows, schema


def observation(n, card=1, side=0):
    row = np.zeros(4 + STATE + BOARD + n * ACTION + 1, dtype=np.int16)
    row[:5] = [1, n, 0, 0, side]
    row[4+STATE:6+STATE] = [card, 1]
    moves = row[4+STATE+BOARD:-1].reshape(n, ACTION)
    moves[:, 0] = np.arange(1, n+1)
    moves[:, 1] = 4
    moves[:, 2] = 1
    return row


class PlayerTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        torch.manual_seed(2)
        cls.net = Policy(schema(), width=32, depth=2)

    def test_rare_print_moves_whole_deal_to_fit(self):
        common = [Sequence([observation(3, 1, s)], 1 - 2*s) for s in (0, 1)]
        rare = [Sequence([observation(3, 2, s)], 1 - 2*s) for s in (0, 1)]
        train, held = preserve_coverage([], common + rare + common)
        self.assertEqual(train, common + rare)
        self.assertEqual(held, common)

    def test_menu_order_hidden_labels_and_padding(self):
        a = observation(251)
        b = a.copy()
        b[2:4], b[-1] = [32, -1], 1
        b[4+STATE+BOARD:-1] = a[4+STATE+BOARD:-1].reshape(-1, ACTION)[::-1].flatten()
        logits, values, beliefs, _ = self.net(*batch_rows([a, b, observation(2)], 'cpu'), hidden=torch.zeros(3, 32))
        torch.testing.assert_close(logits[0], logits[1].flip(0))
        torch.testing.assert_close(values[0], values[1])
        torch.testing.assert_close(beliefs[0], beliefs[1])
        self.assertTrue(logits[0].isfinite().all())
        self.assertTrue(logits[2, 2:].isneginf().all())

    def test_separate_history_and_forced_steps(self):
        corp, runner = observation(3), observation(2, side=1)
        forced = observation(1)
        zero = torch.zeros(1, 32)
        _, _, _, carry = self.net(*batch_rows([forced], 'cpu'), hidden=zero)
        single = self.net(*batch_rows([corp], 'cpu'), hidden=carry)[0]
        batch = self.net(*batch_rows([forced, corp, runner, runner], 'cpu'), hidden=torch.zeros(2, 32))[0]
        torch.testing.assert_close(single[0], batch[1])
        # The forced step affects memory and value but earns no policy loss.
        metrics = update(self.net, None, [(Sequence([forced, corp], 1), 0),
                                         (Sequence([runner], -1), 0)], 2, False, False)
        self.assertEqual(metrics[0].item(), 2)
        self.assertEqual(metrics[3].item(), 3)
        self.assertTrue(metrics.isfinite().all())

    def test_gae_counts_decisions_not_forced_prompts(self):
        seq = Sequence([observation(n) for n in (2, 1, 1, 2, 1)], -1,
                       [(0, x, np.zeros(32)) for x in (.1, .7, -.9, .2, .8)])
        credit(seq, .5, .75)
        # The next voluntary decision's value is .2. Its outcome is -1.
        np.testing.assert_allclose(seq.returns, [-.7, -.7, -.7, -1., -1.])
        np.testing.assert_allclose(seq.advantages[[0, 3]], [-.5, -1.2])
        credit(seq, 1., 1.)
        np.testing.assert_allclose(seq.returns, -np.ones(5))
        np.testing.assert_allclose(seq.advantages, [-1.1, -1.7, -.1, -1.2, -1.8])


if __name__ == '__main__':
    unittest.main()
