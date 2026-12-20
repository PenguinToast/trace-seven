"""Paired actor routing, masks, input visibility and per-seat memory."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_capacity import DEFAULT, budget
from actor_speed import OrderedForward
from model import Policy
from paired_shape import HEADER, PLAN, PairedForward, groups, route
from test_actor_compact import frame
from test_actor_speed import linked
from test_belief_loss import SPEC


class PairedShapeTests(unittest.TestCase):
    def test_all_slots_fit_without_losing_tail_or_spill(self):
        self.assertEqual(len(set(PLAN)), len(DEFAULT))
        self.assertTrue(all(x <= y for x, y in zip(
            budget([shape for key in PLAN for shape in groups(key)]), budget(DEFAULT))))
        widths = [(128, 16)] * 384
        for wide in (0, 1, 31, 32, 33, 384):
            widths[:wide] = [(192, 64)] * wide
            key, rows = route(widths)
            self.assertEqual(key[3], 32 if wide <= 32 else 384)
            self.assertEqual(sorted(i for part in rows for i in part), list(range(384)))
            for (n, b, a), part in zip(groups(key), rows, strict=True):
                self.assertLessEqual(len(part), n)
                self.assertTrue(all(widths[i][0] <= b and widths[i][1] <= a for i in part))
        self.assertIsNone(route([(192, 65)]))
        self.assertIsNone(route([(193, 1)]))
        self.assertIsNone(route([(3, 1)] * 385))

    @torch.inference_mode()
    def test_changing_groups_with_padding_fallback_and_nonconsecutive_turns(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)
        torch.set_num_threads(1)
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(614)
            net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=3).eval()
        stock, paired = OrderedForward(net, 64), PairedForward(net, 64)

        def check(batch):
            # Changing the hidden-label tail cannot change any model input.
            masked = []
            for item in batch:
                board = HEADER.unpack_from(item['row'])[0]
                masked.append(dict(item, row=item['row'][:-2*board]+b'\xff\xff'*board))
            x = stock.step(masked, bf16=False)
            y = paired.step(batch, bf16=False)
            for i in range(3):
                torch.testing.assert_close(x[i], y[i], atol=1e-5, rtol=1e-5)
            torch.testing.assert_close(stock._history, paired._history, atol=1e-5, rtol=1e-5)

        for turn in range(4):
            # Move a long menu and a large board between rows. On the last
            # frame the full group is empty but still has graph padding.
            batch = [frame(i, (i+turn) % 2, 190 if i == turn else 9,
                           61 if i == turn+4 else 3, label=turn)
                     for i in reversed(range(50))]
            check(batch if turn < 3 else batch[:40])
        self.assertEqual(paired.fast.coverage[(56, 144, 16, 8)], 4)
        check([linked(1, True, 32), frame(0, False, 5, 2)])
        check([frame(9, False, 5, 65)])
        check([frame(9, True, 193, 1)])
        self.assertEqual(paired.stats['ordinary'], 4)
        check([frame(9, False, 7, 2), frame(1, True, 191, 38)])
        check([frame(9, True, 7, 2)])
        self.assertEqual(len(paired.fast.entries), 3)


if __name__ == '__main__':
    unittest.main()
