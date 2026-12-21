"""E1088. Exercise the same Python/Rust ABI as the actor on CPU."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_route
from compact_packet import Index
from inference import bucket


def frame(boards, actions=1):
    body = bytearray()
    for deal, pieces in enumerate(boards):
        b = len(pieces)
        data = np.zeros(52+33*b+36*actions, dtype='<i2')
        data[:5] = (b, actions, -1, 0, deal % 2)
        split = 52+32*b
        board = data[52:split].reshape(b, 32)
        board[:, 1] = 3
        for i, (identity, left, right) in enumerate(pieces):
            board[i, [0, 20, 21]] = (identity, left, right)
        data[split+1:-b:36] = 1
        data[-b:] = -1
        body.extend(np.array([deal, len(data)], dtype='<u4').tobytes())
        body.extend(data.tobytes())
    return np.array([0x37545003+31, len(body), len(boards), 0], dtype='<u4').tobytes(), bytes(body)


class Routing:
    def setUp(self):
        self.router = actor_route.Router(self.library)
        self.index = Index(self.library, 1100, 1100)

    def feed(self, boards, actions=1):
        header, body = frame(boards, actions)
        return self.router.route(body, self.index.rows(header, body))

    def test_linked_senders_targets_and_padding_are_private(self):
        a, b = (1, 0, 0), (1, 4, 3)
        key, inverse, plan = self.feed([[a, b, a, a, a], [a, b, a, a, a]])
        self.assertEqual(key, (4, 160, 32))
        self.assertEqual(inverse.shape, (640,))
        self.assertEqual(plan.shape, (160, 3))
        self.assertEqual(plan[:7].tolist(), [[0, 0, 0], [1, 4, 3], [2, 0, 0], [3, 0, 0],
                                           [161, 7, 6], [162, 0, 0], [163, 0, 0]])
        expected = torch.full((4, 160), 159, dtype=torch.int32)
        expected[0, :5] = torch.tensor([0, 1, 2, 3, 0])
        expected[1, :5] = torch.tensor([0, 4, 5, 6, 0])
        self.assertTrue(torch.equal(inverse, expected.ravel()))
        self.assertTrue((plan[7:] == torch.tensor([5, 0, 0])).all())

    def test_last_group_reserved_and_failures_do_not_publish(self):
        pieces = [(i, 0, 0) for i in range(40)]
        _, inverse, plan = self.feed([pieces[:39]])
        original = inverse.clone(), plan.clone()
        self.assertEqual(plan[-1].tolist(), [39, 0, 0])
        self.assertIsNone(self.feed([pieces]))
        self.assertIsNone(self.feed([[pieces[0]]*160]))  # No zero in the dense source.
        self.assertTrue(torch.equal(inverse, original[0]) and torch.equal(plan, original[1]))
        _, other, routes = self.feed([[pieces[-1]]])
        self.assertTrue((other[1:] == 39).all() and (routes[1:] == torch.tensor([1, 0, 0])).all())
        self.assertEqual(routes[0].tolist(), [0, 0, 0])

    def test_invalid_body_offsets_links_and_aliasing(self):
        header, body = frame([[(1, 0, 0)], [(2, 0, 0)]])
        rows = self.index.rows(header, body)
        _, inverse, plan = self.router.route(body, rows)
        before = inverse.clone(), plan.clone()
        for index in (0, 1, 2, 3, 4, 5):
            wrong = rows.copy()
            wrong[1, index] += 1
            with self.assertRaises(ValueError):
                self.router.route(body, wrong)
        for pos in (20, 21):
            broken = bytearray(body)
            broken[(int(rows[1, 2])+52+pos)*2] = 2
            with self.assertRaises(ValueError):
                self.router.route(bytes(broken), rows)
        for payload, malformed in [(body[:-1], rows), (body+b'x', rows), (body, rows[::-1]),
                                    (body, rows.astype(np.int64)), (body, rows[:0])]:
            with self.assertRaises(ValueError):
                self.router.route(payload, malformed)
        self.assertTrue(torch.equal(inverse, before[0]) and torch.equal(plan, before[1]))
        alias = inverse[:16].view(2, 8).numpy()
        alias[:] = rows
        with self.assertRaisesRegex(ValueError, 'Aliased'):
            self.router.route(body, alias)

    def test_short_native_buffers_reject_before_publication(self):
        header, body = frame([[(9, 0, 0)]])
        rows = self.index.rows(header, body)
        outputs = np.full(160+3*40, -1, dtype=np.int32)
        ptr = outputs.ctypes.data
        work = self.router._work
        for size, dense, cap in [(work.nbytes-1, 160, 40), (work.nbytes, 159, 40),
                                 (work.nbytes, 160, 39)]:
            result = self.router._route(body, len(body), rows.ctypes.data, 1, 160,
                                        work.ctypes.data, size, ptr, dense, ptr+640, cap)
            self.assertLess(result, 0)
            self.assertTrue((outputs == -1).all())

    def test_collision_requires_all_64_bytes(self):
        header, body = frame([[(9, 0, 0)]*4])
        # Flipping the high bit of the last word leaves the low 15 bits of
        # E1082's final rotated hash unchanged. It must evict, never merge.
        payload = bytearray(body)
        payload[8 + 2*52 + 64 + 63] ^= 128
        body = bytes(payload)
        _, inverse, plan = self.router.route(body, self.index.rows(header, body))
        self.assertEqual(inverse[:4].tolist(), [0, 1, 2, 2])
        self.assertEqual(plan[:3, 0].tolist(), [0, 1, 2])

    def test_group_indices_above_signed_int16(self):
        _, inverse, plan = self.feed([[(7, 1, 1)]*40]*1024, 64)
        self.assertEqual(inverse.view(1024, 192)[-1, 39].item(), 40959)
        self.assertEqual(plan[40959].tolist(), [1023*192 + 39, 40921, 40921])

    def test_compact_and_large_buckets_and_dynamic_fallback(self):
        piece = [(7, 0, 0)]
        for n, b, a in ((1, 1, 32), (33, 160, 32), (97, 2, 33), (385, 161, 1),
                        (769, 1, 64), (1024, 1, 1), (1025, 1, 1), (1, 193, 1), (1, 1, 65)):
            key = bucket(n, b, a, compact=True)
            result = self.feed([piece*b]+[piece]*(n-1), a)
            if key is None:
                self.assertIsNone(result)
            else:
                self.assertEqual(result[0], key)
                self.assertEqual(len(result[1]), key[0]*key[1])
                self.assertEqual(len(result[2]), key[0]*key[1]//4)


class TestRouter(unittest.TestCase):
    def test_ffi(self):
        # Leave no locked Windows DLL behind after the test process exits.
        with tempfile.TemporaryDirectory() as folder:
            library = actor_route.build(folder)
            subprocess.run([sys.executable, '-IB', __file__, '--ffi', library], check=True)


if __name__ == '__main__':
    if sys.argv[1:2] == ['--ffi']:
        class Loaded(Routing, unittest.TestCase):
            library = Path(sys.argv[2])

        unittest.main(argv=[__file__, 'Loaded'])
    else:
        unittest.main()
