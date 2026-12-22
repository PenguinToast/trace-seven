"""E1410. Width exposure uses original slot occupancy, never reduced replay shard sizes."""
from io import BytesIO
from itertools import product
from pathlib import Path
import struct
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from menu_pressure import Capture, active, occupancy, summarize


class Pressure(unittest.TestCase):
    def test_refills_match_a_frame_at_a_time(self):
        for lengths in product((1, 2, 3), repeat=6):
            for width in (1, 2, 3, 4):
                starts, ends = occupancy(lengths, width)
                left = [0]*width
                deal = t = 0
                while deal < len(lengths) or any(left):
                    for j in range(width):
                        if not left[j] and deal < len(lengths):
                            self.assertEqual(starts[deal], t)
                            left[j] = lengths[deal]
                            deal += 1
                    self.assertEqual(active(ends, t), sum(n > 0 for n in left))
                    left = [max(n-1, 0) for n in left]
                    t += 1
                self.assertEqual(active(ends, t), 0)
        for lengths, width in [([1, 0], 1), ([1], 2), ([3], 0)]:
            with self.assertRaises(ValueError):
                occupancy(lengths, width)

    def test_two_menus_one_dense_frame(self):
        rows = [('lane1/0030', 183, 453, 248, 33),
                ('lane1/0030', 215, 453, 248, 40),
                ('lane1/0030', 215, 454, 97, 33),
                ('lane1/0031', 183, 453, 384, 211)]
        self.assertEqual(summarize(rows), dict(games=3, menus=4, frames=3, over_budget=2,
                                              at_least_248=2, full=1, peak=384))
        with self.assertRaises(ValueError):
            summarize(rows + [('lane1/0030', 85, 453, 249, 0)])

    def test_capture_uses_menu_ids_not_chosen_index(self):
        names = [2*j+1 for j in range(251)]
        words = 52+33+36*251
        body = bytearray(8+2*words)
        struct.pack_into('<II5h', body, 0, 0, words, 1, 251, -1, 0, 0)
        for j, key in enumerate(names):
            struct.pack_into('<h', body, 8+2*(52+32)+72*j, key)
        header = struct.pack('<4I', 0, len(body), 1, 0)
        rows = [dict(stem='lane0/0000', deal=401, choices=[0], start=2, ends=[2, 3, 4])]

        def capture(expected):
            hits = []
            reader = Capture(BytesIO(header+body), rows, expected, hits)
            self.assertEqual(reader.read(16), header)
            self.assertEqual(reader.read(len(body)), body)
            return hits

        self.assertEqual(capture(names), [('lane0/0000', 401, 2, 2, 0)])
        with self.assertRaisesRegex(ValueError, 'Unexpected naming menu'):
            capture(names[::-1])


if __name__ == '__main__':
    unittest.main()
