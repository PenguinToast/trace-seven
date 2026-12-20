"""Exercise legal readout packing through real compact policy and seat memory."""
import os
from pathlib import Path
import sys
import unittest

os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_readout import CompactReadout, OrderedForward, order
from model import Policy
from test_actor_compact import frame
from test_actor_speed import linked
from test_belief_loss import SPEC


def supports_cuda_actor():
    if torch.__version__.split('+')[0] != '2.9.1' or not torch.cuda.is_available():
        return False
    try:
        import triton
    except ImportError:
        return False
    return triton.__version__ == '3.5.1' and torch.cuda.is_bf16_supported()


class FixedReadoutTests(unittest.TestCase):
    def test_legal_first_preserves_row_order_without_repeated_padding(self):
        mask = torch.tensor([[1, 0, 0, 0], [1, 1, 1, 1], [1, 1, 0, 0]], dtype=torch.bool)
        self.assertEqual(order(mask, 9).tolist(), [0, 4, 5, 6, 7, 8, 9, 1, 2])
        with self.assertRaisesRegex(RuntimeError, 'Overflow'):
            order(mask, 6)

    def setUp(self):
        self.addCleanup(torch.use_deterministic_algorithms, torch.are_deterministic_algorithms_enabled(),
                        warn_only=torch.is_deterministic_algorithms_warn_only_enabled())
        torch.use_deterministic_algorithms(True)
        torch.set_num_threads(1)

    @unittest.skipUnless(supports_cuda_actor(), 'Requires BF16 GPU, Torch 2.9.1 and Triton 3.5.1')
    @torch.inference_mode()
    def test_graph_replays_a_changed_mask_after_two_eager_overflows(self):
        with torch.random.fork_rng(devices=[torch.cuda.current_device()]):
            torch.manual_seed(591)
            net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=3).eval().cuda()
        control, test = OrderedForward(net, 19), CompactReadout(net, 19)
        # 13 synthetic moves for padded seats plus 18*12+27 reaches the
        # 256-slot cap exactly. Shift the long menu after the first replay.
        for k, count in enumerate((27, 24, 28, 31, 27)):
            batch = [frame(i, k%2, 32, count if i == k else 12) for i in range(19)]
            x, y = [actor.step(batch, bf16=True) for actor in (control, test)]
            for j in range(3):
                torch.testing.assert_close(x[j], y[j], atol=0, rtol=0)
            torch.testing.assert_close(control._history, test._history, atol=0, rtol=0)
        self.assertEqual(test.coverage['packed'], 3)
        self.assertEqual(test.coverage['overflow'], 2)
        self.assertEqual((control.fast.replays, test.fast.replays), (5, 3))
        self.assertFalse(test.fast.oom or test.fast.fallback or control.fast.fallback)

    @torch.inference_mode()
    def test_large_menu_within_budget_then_overflow_and_return_for_both_seats(self):
        with torch.random.fork_rng(devices=[]):
            torch.manual_seed(591)
            net = Policy(dict(SPEC, profile='manual-compact-9-pass'), width=192, depth=3).eval()
        control, test = OrderedForward(net, 32), CompactReadout(net, 32)
        for runner in (True, False):
            # One 32-move menu fits alongside ordinary menus. 9*32 live
            # moves overflows the joint budget. The final frame has pad seats.
            for moves in ([32]+[2]*31, [9]*32, [16]*32, [2]*19):
                batch = [frame(i, runner, 18, m) for i, m in enumerate(moves)]
                x, y = [actor.step(batch, bf16=False) for actor in (control, test)]
                for i in range(3):
                    torch.testing.assert_close(y[i], x[i])
                torch.testing.assert_close(test._history, control._history)
        self.assertEqual(test.coverage['overflow'], 4)
        self.assertEqual(test.coverage['packed'], 4)
        self.assertLess(test.coverage['computed'], test.coverage['total'])
        # Ordinary fallback for wide link fan-in and oversized menus.
        for batch in ([linked(0, True, 32)], [frame(0, False, 7, 65)]):
            x, y = [actor.step(batch, bf16=False) for actor in (control, test)]
            torch.testing.assert_close(x[0], y[0])
        self.assertEqual(test.stats['ordinary'], 2)


if __name__ == '__main__':
    unittest.main()
