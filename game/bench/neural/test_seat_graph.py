"""Exercise the captured seat bank on both padded and uncaptured moves."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_compact import stock
from model import Policy
from seat_graph import SeatForward
from test_actor_compact import frame
from test_belief_loss import SPEC


class SeatTests(unittest.TestCase):
    def test_changed_order_and_padding_only_advance_selected_seats(self):
        torch.set_num_threads(1)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(622)
            net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=3).eval()
        ref, test = stock(net, 10), SeatForward(net, 10)
        for turn, (count, board, moves) in enumerate(((9, 11, 9), (10, 179, 13), (2, 7, 65),
                                                        (9, 9, 7), (5, 6, 3), (10, 190, 41))):
            batch = [frame(i, (i+turn) % 2, board-i%3, moves-i%3, label=i+turn)
                     for i in reversed(range(count))]
            masked = [dict(x, row=x['row'][:-2*(board-x['i']%3)]+b'\xff\xff'*(board-x['i']%3)) for x in batch]
            x = ref.step(masked, bf16=False)
            y = test.step(batch, bf16=False)
            for i in range(3):
                torch.testing.assert_close(x[i], y[i], atol=0, rtol=0)
            torch.testing.assert_close(test._history, ref._history, atol=0, rtol=0)
        self.assertEqual(test.captures.fallback, 1)
        self.assertEqual(len(test.captures.entries), 3)
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            test.step([batch[0], batch[0]], bf16=False)
        with self.assertRaisesRegex(ValueError, 'seat'):
            test.step([frame(10, False, 6, 2)], bf16=False)
        with self.assertRaisesRegex(ValueError, 'input'):
            test.step([dict(batch[0], row=batch[0]['row'][:-2])], bf16=False)
        torch.testing.assert_close(test._history, ref._history, atol=0, rtol=0)


if __name__ == '__main__':
    unittest.main()
