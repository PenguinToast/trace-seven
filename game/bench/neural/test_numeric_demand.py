"""E1065. Check compact replay metering and call-weighted CUDA estimates on CPU."""
from io import BytesIO
from pathlib import Path
import struct
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from numeric_demand import Capture, SHAPES, summarize


def frame(finished, *rows):
    body = bytearray(finished * 16)
    for deal, (board, menu) in enumerate(rows):
        words = 52 + 33*board + 36*menu
        body.extend(struct.pack('<IIhh', deal, words, board, menu))
        body.extend(bytes(2*(words-2)))
    return struct.pack('<4I', 0x37545003 + 31, len(body), len(rows), finished), body


def profile():
    rows = []
    for dist, sign in [('sweep', 1), ('sparse', -1)]:
        for shape in SHAPES:
            rows.append(dict(shape=list(shape), distribution=dist, bits_match=True,
                             median_saved_us=sign * (10 if shape[1] == 160 else 50)))
    return dict(device='Test GPU', timing='CUDA event us per operand triple', rows=rows)


class NumericDemand(unittest.TestCase):
    def test_capture_counts_real_fields_and_independent_maxima(self):
        frames = [frame(1, (7, 1), (3, 5)), frame(1, (2, 1)), frame(1)]
        meter = Capture(BytesIO(b''.join(part for pair in frames for part in pair)))
        for header, body in frames:
            self.assertEqual(meter.read(16), header)
            self.assertEqual(meter.read(len(body)), body)
        self.assertEqual(meter.batches, {(2, 7, 5): 1, (1, 2, 1): 1})
        self.assertEqual(meter.real, 3*48 + 12*28 + 7*32)
        self.assertEqual(meter.voluntary, 1)

    def test_capture_rejects_missing_last_word(self):
        header, body = frame(1, (7, 1))
        meter = Capture(BytesIO(header + body[:-2]))
        meter.read(16)
        with self.assertRaisesRegex(ValueError, 'Truncated compact frame'):
            meter.read(len(body))

    def test_bucket_merging_and_fallback_have_distinct_costs(self):
        frames = {(2, 50, 3): 2, (4, 160, 32): 1, (5, 161, 1): 2, (8, 170, 65): 7}
        result = summarize(frames, 5, profile())
        self.assertEqual(result['shape_counts'], [[4, 160, 32, 3], [16, 192, 64, 2]])
        self.assertEqual(result['graph_calls'], 5)
        self.assertEqual(result['fallback_calls'], 7)
        self.assertEqual(result['covered_rows'], 18)
        self.assertEqual(result['padded_rows'], 44)
        fields = 12*(48 + 160*28 + 32*32) + 32*(48 + 192*28 + 64*32)
        self.assertEqual(result['padded_fields'], fields)
        self.assertEqual(result['fields_per_game'], fields/5)
        # Each graph call gets one signed delta, independent of its batch size.
        self.assertEqual(result['estimated_savings_ms_per_game'], dict(sweep=0.026, sparse=-0.026))

    def test_profile_requires_both_distributions_and_parity_even_for_unused_shapes(self):
        for change in [dict(bits_match=False), dict(distribution='sweep'),
                       dict(shape=list(SHAPES[-2]))]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                report = profile()
                report['rows'][-1].update(change)
                summarize({(1, 4, 5): 1}, 1, report)

    def test_nonfinite_or_nonnumeric_measurements_never_enter_estimates(self):
        for value in [float('nan'), float('inf'), -float('inf'), None, True, '1']:
            with self.subTest(value=value), self.assertRaises(ValueError):
                report = profile()
                report['rows'][-1]['median_saved_us'] = value
                summarize({(1, 4, 5): 1}, 1, report)

    def test_no_projection_without_measured_graph_work(self):
        for frames, games in [({(4, 193, 1): 3}, 3), ({(4, 1, 1): 2}, 0), ({(385, 1, 1): 1}, 1)]:
            with self.subTest(frames=frames), self.assertRaises(ValueError):
                summarize(frames, games)


if __name__ == '__main__':
    unittest.main()
