"""E1061. CPU checks for the compact field map and exact BF16 operands."""
from math import asinh
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inference import bucket
import numeric_lookup as op


class NumericLookup(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.set_num_threads(1)
        cls.lut = op.table('cpu')

    def test_entire_signed_domain_against_scalar_fp32_then_bf16(self):
        expected = torch.tensor([asinh(i) for i in range(-32768, 32768)], dtype=torch.float32)
        self.assertEqual(self.lut.numel()*self.lut.element_size(), 131072)
        self.assertTrue(torch.equal(self.lut.view(torch.int16), expected.bfloat16().view(torch.int16)))
        # Each table entry also passes through the board's non-adjacent columns.
        frame = op.fixture((16, 160, 32), 'cpu', sweep=True)
        board = op.cpu_lookup(frame, self.lut)[1]
        self.assertTrue(torch.equal(board.flatten()[:65536].view(torch.int16), self.lut.view(torch.int16)))

    def test_all_primary_buckets_without_cuda(self):
        expected = {bucket(n, b, a, compact=True) for n in range(1, 385)
                    for b, a in ((160, 32), (192, 64))}
        self.assertEqual(set(op.SHAPES), expected)
        with patch.object(torch.cuda, 'is_available', side_effect=AssertionError('CUDA probe on CPU')):
            report = op.run()
        self.assertEqual((report['device'], report['bits_match'], report['cases']),
                         ('cpu', True, 2*len(expected)))

    def test_excludes_ids_links_and_action_addresses_preserves_zero_padding(self):
        frame = op.fixture((4, 160, 32), 'cpu', sweep=False)
        _, board, actions = frame
        board[1:, :, :] = 0
        actions[1:, :, :] = 0
        board[:, :, :2] = -32768
        board[:, :, 20:22] = 32767
        actions[:, :, :4] = 32767
        actual = op.cpu_lookup(frame, self.lut)
        op.compare(op.reference(frame), actual)
        self.assertEqual([tuple(x.shape) for x in actual], [(4, 48), (4, 160, 28), (4, 32, 32)])
        self.assertFalse(any(x[1:].count_nonzero().item() for x in actual[1:]))
        # Detect a sign-bit change even though floating +0 and -0 compare equal.
        actual[1][1, 0, 0] = -0.
        with self.assertRaisesRegex(ValueError, 'piece'):
            op.compare(op.reference(frame), actual)

    def test_actual_linear_autocast_matches_without_changing_weights_or_accumulation(self):
        frame = op.fixture((4, 160, 32), 'cpu', sweep=True)
        state, board, actions = frame
        fields = state, torch.cat((board[..., 2:20], board[..., 22:]), -1), actions[..., 4:]
        operands = op.cpu_lookup(frame, self.lut)
        generator = torch.Generator().manual_seed(1061)
        for raw, operand in zip(fields, operands, strict=True):
            params = torch.randn(192, raw.size(-1), generator=generator), torch.randn(192, generator=generator)
            with torch.autocast('cpu', dtype=torch.bfloat16, cache_enabled=False):
                expected = torch.nn.functional.linear(raw.float().asinh(), *params)
                result = torch.nn.functional.linear(operand, *params)
            self.assertIs(result.dtype, torch.bfloat16)
            self.assertTrue(torch.equal(expected.view(torch.int16), result.view(torch.int16)))

    def test_clock_counts_transform_triples_and_requires_balanced_order(self):
        graph, stream, start, end = Mock(), Mock(), Mock(), Mock()
        start.elapsed_time.return_value = 1.6  # milliseconds for all 5 * 8 triples
        self.assertEqual(op.measure(graph, stream, 5, (start, end)), 40.)
        self.assertEqual(graph.replay.call_count, 5)
        end.synchronize.assert_called_once()
        for cycles, replays in ((3, 1), (0, 1), (2, 0)):
            with self.assertRaisesRegex(ValueError, 'positive even cycles'):
                op.run(cycles=cycles, replays=replays)

    def test_reject_invalid_words_layout_and_table_before_launch(self):
        s, b, a = op.fixture((4, 160, 32), 'cpu', sweep=False)
        for i, value in enumerate((-32769, 32768, 2147483647)):
            frame = tuple(t.clone() for t in (s, b, a))
            frame[i].flatten()[-1] = value
            with self.assertRaisesRegex(ValueError, 'signed 16-bit'):
                op.validate(frame, self.lut)
        for frame in ((s.short(), b, a), (s, b, a[:, :, :35].contiguous()), (s, b[:2], a),
                      (s, b[:, ::2], a), (s[:3], b[:3], a[:3]), (s, b, a[:, :16].contiguous())):
            with self.assertRaises(ValueError):
                op.validate(frame, self.lut)
        for lut in (self.lut[:-1], self.lut.float(), self.lut.reshape(256, 256)):
            with self.assertRaisesRegex(ValueError, 'BF16 table'):
                op.validate((s, b, a), lut)
        with self.assertRaisesRegex(ValueError, 'CUDA inputs'):
            op.cuda_lookup((s, b, a), self.lut, None)


if __name__ == '__main__':
    unittest.main()
