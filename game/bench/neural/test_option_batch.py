"""All four learned choices must survive graph bucket padding and reshaping."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from option_policy import Options
from option_batch import pack, crop, select


class OptionBatchTest(unittest.TestCase):
    def test_different_rows_widths_and_executor_slots(self):
        head = Options(7)
        rng = torch.Generator().manual_seed(1302)
        with torch.no_grad():
            for p in head.parameters():
                p.normal_(std=.08, generator=rng)
            x = torch.randn(8, 7, generator=rng)
            z = torch.randn(8, 16, 7, generator=rng)
            score = torch.randn(8, 16, generator=rng)
            score[1, 3:] = -torch.inf
            value = torch.randn(8, generator=rng).tanh()
            data = pack(head, x, z, score, value)
            for n, width in ((8, 16), (6, 7), (3, 4), (1, 1)):
                part = crop(data, n, width)
                self.assertTrue(torch.equal(part[:, 0], value[:n]))
                for shift in range(4):
                    option = (torch.arange(n)+shift)%4
                    expected = head(x[:n], z[:n, :width], score[:n, :width], value[:n], option)
                    for actual, want in zip(select(part, option), expected, strict=True):
                        torch.testing.assert_close(actual, want, equal_nan=False)

    def test_reject_truncated_or_misaligned_readback(self):
        for n, width, columns in [(0, 1, 14), (2, 1, 17), (2, 3, 18), (3, 1, 18)]:
            with self.assertRaises(ValueError):
                crop(torch.zeros(2, columns), n, width)


if __name__ == '__main__':
    unittest.main()
