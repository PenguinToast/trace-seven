"""Fixed-shape rollout inference must retain legal options and each seat's memory."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inference import bucket, buffers, populate, RolloutGraphs
from model import Policy, schema


def inputs(device, n, board, moves):
    state = torch.zeros(n, 48, dtype=torch.int, device=device)
    pieces = torch.zeros(n, board, 32, dtype=torch.int, device=device)
    pieces[:, :, :2] = 1
    actions = torch.zeros(n, moves, 36, dtype=torch.int, device=device)
    actions[:, :, 0] = torch.arange(1, moves + 1, device=device)
    actions[:, :, 1] = 4
    hidden = torch.randn(n, 32, device=device)
    return state, pieces, actions, hidden


class ReplayTest(unittest.TestCase):
    def test_reuse_masks_stale_actions_and_keeps_large_menus_dynamic(self):
        self.assertIsNone(bucket(1, 50, 65))
        self.assertIsNone(bucket(1, 193, 2))
        self.assertIsNone(bucket(193, 1, 2))
        large = inputs('cpu', 15, 45, 22)
        small = inputs('cpu', 3, 4, 2)
        static = buffers(large, bucket(15, 45, 22))
        populate(static, large)
        populate(static, small)
        self.assertFalse(static[1][:, 4:].any())
        self.assertFalse(static[2][:, 2:].any())
        self.assertEqual(static[2][:, :, 1].count_nonzero(1).tolist(), [2]*3 + [1]*13)

    @unittest.skipUnless(torch.cuda.is_available(), 'CUDA hardware required')
    @torch.inference_mode()
    def test_replay_reads_updated_weights_and_never_reuses_another_seats_memory(self):
        net = Policy(schema(2), width=32, depth=2).cuda().eval()
        graph = RolloutGraphs(net, bf16=False)
        previous = None
        for n, b, m in [(8, 24, 6), (3, 13, 4), (6, 10, 3), (1, 1, 65)]:
            data = inputs('cuda', n, b, m)
            net.text.weight.mul_(.25)
            net.eval()  # clear the static card table as at a rollout boundary
            got = graph(*data)
            if previous is not None:
                torch.testing.assert_close(previous, saved, atol=0, rtol=0)
            previous = got[-1]
            saved = previous.clone()
            padded = data
            if m <= 64:
                padded = buffers(data, 16)
                populate(padded, data)
            expected = net(*padded)
            torch.testing.assert_close(got[0], expected[0][:n, :m])
            torch.testing.assert_close(got[1], expected[1][:n])
            torch.testing.assert_close(got[-1], expected[-1][:n])
        self.assertEqual((graph.replays, graph.fallback), (3, 1))


if __name__ == '__main__':
    unittest.main()
