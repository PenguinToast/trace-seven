"""Regression checks for moving the CUDA graph boundaries without clipping menus."""
import itertools
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_capacity as cap
from inference import bucket, buffers, populate
from model import Policy


class CapacityTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        cls.frames = [(360, 113, 19), (61, 144, 21), (65, 155, 39), (218, 142, 33), (2, 164, 66)]
        cls.plan = cap.fit(cls.frames)

    def test_preserve_coverage_and_fallback_with_no_larger_input_pools(self):
        self.assertTrue(cap.KEEP <= set(self.plan))
        self.assertLessEqual(len(self.plan), len(cap.DEFAULT))
        for x, y in zip(cap.budget(self.plan), cap.budget(cap.DEFAULT)):
            self.assertLessEqual(x, y)
        for shape in itertools.product((1, 3, 39, 257, 384, 385), (1, 139, 161, 192, 193), (2, 32, 33, 64, 65)):
            actual = cap.select(self.plan, *shape)
            original = bucket(*shape, compact=True)
            if original is None or shape[0] > 384:
                self.assertEqual(actual, original)
            else:
                self.assertIn(actual, self.plan)
                self.assertTrue(all(x <= y for x, y in zip(shape, actual)))
        reference = sum(cap.macs(bucket(*f, compact=True) or f) for f in self.frames)
        self.assertLess(sum(cap.macs(cap.select(self.plan, *f) or f) for f in self.frames), reference)

    def test_fit_excludes_repeated_deals_even_when_the_network_changed(self):
        with self.assertRaisesRegex(ValueError, 'separate'):
            cap.report(dict(records=[dict(workload=i) for i in (0, 1, 0, 2)]))

    @torch.inference_mode()
    def test_stale_rows_do_not_affect_the_final_target_or_seat_history(self):
        # An action targeting the final live row is still legal after reusing
        # a larger graph. Include hidden cards and links in the observation.
        torch.manual_seed(589)
        net = Policy(dict(version=2, cardIds=['hedge_fund', 'sure_gamble'],
                          dimensions=dict(state=48, board=32, actions=36)), width=16, depth=3).eval()
        n, b, a = 3, 110, 21
        shape = cap.select(self.plan, n, b, a)
        state = torch.zeros(n, 48, dtype=torch.int32)
        state[1, 0] = 1
        board = torch.zeros(n, b, 32, dtype=torch.int32)
        board[:, :2, :2] = torch.tensor([[1, 1], [2, 2]])
        board[:, 2:, 1] = 14
        board[:, 2, 21] = b
        actions = torch.zeros(n, a, 36, dtype=torch.int32)
        actions[:, :, 1] = 1
        actions[:, -1, 3] = b
        inputs = state, board, actions, torch.randn(n, 16)
        static = buffers(inputs, shape)
        static[1].fill_(12)
        static[2].fill_(8)
        populate(static, inputs)
        ref = net(*inputs)
        actual = net(*static)
        self.assertTrue(actual[0][:n, a:].isneginf().all())
        for i, item in enumerate(ref):
            value = actual[i][:n]
            torch.testing.assert_close(value[:, :item.shape[1]] if i in (0, 2) else value, item)


if __name__ == '__main__':
    unittest.main()
