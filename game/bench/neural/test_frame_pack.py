"""CPU-only checks. Set FRAME_PACK_LIBRARY to the library built per frame_pack.py."""
import os
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from frame_pack import FrameForward, FramePacker
from model import Policy
from native import HEADER, END, ROW, POLICY_MAGIC
from native_forward import Forward
from test_native_forward import SPEC, request


LIBRARY = os.environ.get('FRAME_PACK_LIBRARY')
MAGIC = POLICY_MAGIC + 4 * (7 - 2) + 3


def frame(rows, *, done=(), magic=MAGIC):
    payload = bytearray()
    for i, winner, steps, passes in done:
        payload += END.pack(i, winner, steps)
        if (magic - POLICY_MAGIC) & 1:
            payload += passes.to_bytes(4, 'little')
    for row in rows:
        payload += ROW.pack(row['i'], len(row['row']) // 2) + row['row']
    return HEADER.pack(magic, len(payload), len(rows), len(done)), bytes(payload)


def packer(games=4, **kwargs):
    return FramePacker(LIBRARY, games, len(SPEC['cardIds']),
                       profile=SPEC['profile'] + '-pass', shadow=True, **kwargs)


@unittest.skipUnless(LIBRARY, 'Set FRAME_PACK_LIBRARY to the compiled frame_pack library')
class FramePackTest(unittest.TestCase):
    def test_repeated_local_ids_do_not_mix_history_or_corrupt_next_queue(self):
        net = Policy(dict(SPEC, profile=SPEC['profile']+'-pass'), width=16, depth=1).eval()
        baseline = Forward(net, None, 4, optimized=True)
        current = FrameForward(net, None, 4, LIBRARY)
        stagers = {offset: current.stager(offset, 2) for offset in (0, 2)}
        for i, first in enumerate([0, 2, 0, 2, 2, 0]):
            rows = [request(1, 'runner', 3+i, 5), request(0, 'corp', 5, 3+i)]
            batch = [dict(r, i=first+r['i']) for r in rows]
            wire = frame(rows)
            with self.assertRaisesRegex(ValueError, 'history mapping'):
                current.run_frame(batch, stagers[2-first], wire)
            expected = baseline.run(batch)
            actual = current.run_frame(batch, stagers[first], wire)
            np.testing.assert_array_equal(actual, expected)
            self.assertTrue(torch.equal(current._history, baseline._history))
            self.assertEqual(current.upload_bytes, baseline.upload_bytes)
        with self.assertRaisesRegex(ValueError, 'Missing binary'):
            current.run(batch)

    def test_zero_padding_after_growth_and_poison_with_retry_history_ids(self):
        games = 20001
        ids = [37, 199, 20000, 22]
        fast = packer(games, ordinals=ids)
        net = SimpleNamespace(width=1, spec=SPEC, device=torch.device('cpu'))
        baseline = Forward(net, None, games, optimized=True)
        for rows, done in [
            ([request(2, 'runner', 2, 1)], []),
            ([request(3, 'runner', 3, 65), request(2, 'corp', 193, 1)], [(0, 2, 5, 4)]),
            ([request(2, 'runner', 12, 1), request(1, 'corp', 3, 5)], [(3, 0, 9, 0)]),
            ([request(1, 'runner', 1, 1)], [(2, 1, 27, 4)]),
        ]:
            fast._host.fill_(12345)
            slots = [2*ids[row['i']] + int(row['side'] == 'runner') for row in rows]
            expected, index = baseline._pack(rows, slots)
            inputs, actual = fast.pack(*frame(rows, done=done))
            self.assertEqual(actual.tolist(), slots)
            self.assertTrue(torch.equal(actual, index))
            self.assertEqual(fast.shape, (len(rows), expected[1].size(1), expected[2].size(1)))
            for x, y in zip(inputs, expected, strict=True):
                self.assertTrue(torch.equal(x, y))
            n, b, a = fast.shape
            words = n * (4 + 48 + b * 32 + a * 36)
            self.assertTrue(torch.equal(fast._host[:words], baseline._host[:words]))
            if n == 1 and a == b == 1:
                self.assertTrue(torch.all(fast._host[words:] == 12345))

    def test_untrusted_row_cannot_write_even_a_valid_prefix_or_hide_an_action(self):
        fast = packer()
        first = request(3, 'runner', 5, 4)
        second = request(1, 'corp', 2, 2)
        fast.stage(*frame([first, second]))
        fast._host.fill_(231)
        pieces = 52
        actions = pieces + 2*32
        # Pointer 3 fits the padded batch but would link outside seat two.
        for field, value in [
            (0, -1), (1, 0), (2, 1), (3, -2), (4, 2), (7, 32), (8, -1), (28, 32),
            (pieces, 3), (pieces+1, 0), (pieces+20, 3), (pieces+21, -1),
            (actions, -1), (actions+1, 128), (actions+2, 3), (actions+3, -1),
            (actions+36+1, 0), (-2, 0), (-1, 1),
        ]:
            with self.subTest(field=field, value=value):
                row = np.frombuffer(second['row'], dtype='<i2').copy()
                row[field] = value
                with self.assertRaises(ValueError):
                    fast.stage(*frame([first, dict(second, row=row.tobytes())]))
                self.assertTrue(torch.all(fast._host == 231))

    def test_reject_corrupt_envelopes_and_retired_deals(self):
        item = request(0, 'corp', 3, 1)
        header, body = frame([item])
        fast = packer()
        for h, data in [
            (header[:-1], body), (header, body[:-1]), (header, bytearray(body)),
            (HEADER.pack(MAGIC, len(body), 2**32 - 1, 0), body),
            (HEADER.pack(MAGIC, len(body) + 2, 1, 0), body + bytes(2)),
            (header, ROW.pack(0, 2**32 - 1) + body[8:]),
            frame([item], magic=MAGIC - 1), frame([item, item]),
            frame([dict(item, i=4)]), frame([item], done=[(0, 1, 3, 2)]),
            frame([item], done=[(1, 1, 3, 2), (1, 1, 3, 2)]),
            frame([item], done=[(1, 0, 3, 3)]), frame([item], done=[(1, 3, 9, 0)]),
            frame([item], done=[(1, 1, 24001, 2)]),
        ]:
            with self.assertRaises(ValueError):
                fast.pack(h, data)
        for mapping in ([2, 2], [4], [-1], [], [True]):
            with self.assertRaises(ValueError):
                packer(ordinals=mapping)

    def test_ceiling_is_on_padded_frame_and_pass_free_terminal_layout_is_distinct(self):
        rows = [request(0, 'corp', 17, 1), request(2, 'runner', 1, 21)]
        size = 2 * len(rows) * (4 + 48 + 17*32 + 21*36)
        header, body = frame(rows)
        self.assertLess(len(body), size - 2)
        with self.assertRaisesRegex(ValueError, 'limit'):
            packer(max_bytes=size-2).pack(header, body)
        self.assertEqual(2*packer(max_bytes=size).stage(header, body).numel(), size)
        fast = FramePacker(LIBRARY, 3, 2, profile=SPEC['profile'], shadow=False)
        _, slots = fast.pack(*frame(rows, done=[(1, 1, 6, 0)], magic=MAGIC - 3))
        self.assertEqual(slots.tolist(), [0, 5])
        with self.assertRaises(ValueError):
            fast.pack(*frame(rows, done=[(1, 2, 6, 0)], magic=MAGIC - 3))


if __name__ == '__main__':
    unittest.main()
