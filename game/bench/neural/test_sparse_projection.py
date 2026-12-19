"""Numerical and coverage checks for occupied host/server projections."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sparse_projection as projection
import torch


class SparseProjection(unittest.TestCase):
    def test_signed_zero_is_numerically_equal_but_not_bitwise_identical(self):
        check = projection.difference(torch.tensor([0.]), torch.tensor([-0.]))
        self.assertEqual(check, dict(exact=False, max_abs=0., relative_l2=0.))
        with self.assertRaisesRegex(ValueError, 'Nonfinite'):
            projection.difference(torch.tensor([1.]), torch.tensor([float('nan')]))

    def test_sender_in_both_channels_and_duplicate_targets(self):
        links = torch.zeros(3, 19, 2, dtype=torch.int32)
        links[0, 1] = torch.tensor([4, 4])
        links[0, 6] = torch.tensor([4, 0])
        links[2, 7] = torch.tensor([0, 4])
        send, receive = projection.selectors(links, 'cpu')
        self.assertEqual(send.tolist(), [1, 6, 45])
        self.assertEqual(receive.tolist(), [3, 41])
        for bf16 in (False, True):
            result = projection.bench(links, bf16=bf16, repeat=1)
            self.assertEqual(result['projected'], [3, 2])
            self.assertEqual(set(result['checks']), {'output', 'input_grad', 'send.layer.0.weight',
                'send.layer.0.bias', 'receive.layer.weight', 'local_norm.weight', 'local_norm.bias'})
            for name, check in result['checks'].items():
                self.assertLess(check['relative_l2'], .02 if bf16 else 2e-5, name)

    def test_empty_links_preserve_gradient_presence(self):
        result = projection.bench(torch.zeros(2, 3, 2, dtype=torch.int32), repeat=1)
        self.assertEqual(result['projected'], [0, 0])
        self.assertTrue(all(c['exact'] for c in result['checks'].values()))

    def test_fan_in_and_round_wide_fallback(self):
        links = torch.zeros(2, 32, 2, dtype=torch.int32)
        links[1, 1:, 0] = 1  # 31 active and the null self-send at slot one
        with self.assertRaisesRegex(ValueError, 'round fallback'):
            projection.guard(links, 'none')
        for mode in ('links', 'dense'):
            result = projection.bench(links, fallback=mode, bf16=True, repeat=1)
            self.assertEqual(result['projected'], [64, 64])
            self.assertTrue(all(c['exact'] for c in result['checks'].values()))
            links.zero_()  # This batch also inherits the whole-round fallback.
        links[0, 0, 1] = 33
        with self.assertRaisesRegex(ValueError, 'local link'):
            projection.guard(links, 'dense')


if __name__ == '__main__':
    unittest.main()
