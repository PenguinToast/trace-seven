"""Signed compact row validation and the optional one-frame staging view."""
import hashlib
from io import BytesIO
from struct import pack, pack_into
from types import SimpleNamespace
import unittest

from native import Driver, HEADER, POLICY_MAGIC


def observation(seat, board=3, actions=2):
    data = bytearray((52 + board*33 + actions*36)*2)
    pack_into('<5h', data, 0, board, actions, -1, 0, seat)
    data[-board*2:] = b'\xff\xff' * board
    return bytes(data)


def frame(rows, terminals=()):
    body = b''.join(pack('<4I', *end) for end in terminals)
    body += b''.join(pack('<II', deal, len(row)//2) + row for deal, row in rows)
    return HEADER.pack(POLICY_MAGIC + 3, len(body), len(rows), len(terminals)), body


def driver(wire, games=1, **kwargs):
    proc = SimpleNamespace(stdin=BytesIO(), stdout=BytesIO(wire))
    jobs = [dict(index=i, corp='net', runner='past') for i in range(games)]
    return Driver(proc, jobs, min(2, games), forced_passes=True, shadow=True, **kwargs)


class FrameTests(unittest.TestCase):
    def test_raw_frames_retain_wire_order_only_until_send(self):
        corp, runner = observation(0, 131, 259), observation(1)
        first = frame([(0, corp), (1, runner)])
        second = frame([(2, runner), (1, corp)], [(0, 1, 3, 2)])
        final = frame([], [(1, 0, 2, 0), (2, 2, 1, 0)])
        wire = b''.join(first + second + final)
        for keep, defer in [(False, False), (True, False), (True, True)]:
            with self.subTest(keep=keep, defer=defer):
                d = driver(wire, 3, keep_frame=keep, defer_hashes=defer)
                self.assertIsNone(d.frame)
                reply = d.receive(0)
                self.assertEqual(d.frame, first if keep else None)
                self.assertEqual(reply, dict(results=[], batch=[
                    dict(i=0, pilot='net', side='corp', row=corp),
                    dict(i=1, pilot='past', side='runner', row=runner)]))
                self.assertEqual(d.pending, [(0, 259), (1, 2)])
                self.assertIsInstance(reply['batch'][0]['row'], bytes)
                reply['batch'][0]['row'] = b'changed'
                d.send(0, [258, 1])
                self.assertIsNone(d.frame)
                reply = d.receive(0)
                self.assertEqual(d.frame, second if keep else None)
                self.assertEqual(reply['results'], [dict(i=0, winner='runner', steps=3, forced_passes=2)])
                self.assertEqual([x['i'] for x in reply['batch']], [2, 1])
                d.drain_hashes()
                d.send(0, [0, 3])
                self.assertIsNone(d.frame)
                self.assertEqual(d.receive(0), dict(batch=[], results=[
                    dict(i=1, winner='corp', steps=2, forced_passes=0),
                    dict(i=2, winner=None, steps=1, forced_passes=0)]))
                self.assertIsNone(d.frame)
                self.assertEqual(d.trace, [[258], [1, 3], [0]])
                self.assertEqual(d.process.stdin.getvalue(), pack('<4I', 258, 1, 0, 3))
                for h, episodes in zip(d.hashes, [[(corp, 258)], [(runner, 1), (corp, 3)], [(runner, 0)]], strict=True):
                    expected = b''.join(pack('<I', len(row)) + row + pack('<I', move) for row, move in episodes)
                    self.assertEqual(h.digest(), hashlib.sha256(expected).digest())

    def test_rejected_moves_and_repeated_receive_expire_the_frame(self):
        wire = b''.join(frame([(0, observation(0))]))
        for invalid in (-1, 2, 65536, None):
            d = driver(wire, keep_frame=True)
            d.receive(0)
            if invalid is None:
                self.assertRaises(RuntimeError, d.receive, 0)
            else:
                self.assertRaises(ValueError, d.send, 0, [invalid])
            self.assertIsNone(d.frame)
            self.assertFalse(d.process.stdin.getvalue())
            d.send(0, [1])
            self.assertEqual(d.trace, [[1]])

    def test_invalid_signed_headers_sizes_and_labels_publish_no_frame(self):
        good = observation(0)
        first = pack('<II', 0, len(good)//2) + good
        def reject(tail):
            wire = HEADER.pack(POLICY_MAGIC + 3, len(first + tail), 2, 0) + first + tail
            d = driver(wire, 2, keep_frame=True, defer_hashes=True)
            self.assertRaises(ValueError, d.receive, 0)
            self.assertIsNone(d.frame)
            self.assertFalse(d.pending)
            d.drain_hashes()
            self.assertEqual(d.hashes[0].digest(), hashlib.sha256().digest())

        for column, values in ((0, (-32768, -1, 0, 4, 32767)), (1, (-1, 0, 1, 32767)),
                               (2, (0, -2)), (3, (-1, 1)), (4, (-1, 2)), (-3, (0,)), (-1, (-2,))):
            for value in values:
                with self.subTest(column=column, value=value):
                    bad = bytearray(good)
                    pack_into('<h', bad, column*2, value)
                    reject(pack('<II', 1, len(bad)//2) + bad)
        prefix = pack('<II', 1, len(good)//2)
        for tail in (prefix[:-1], prefix + good[:-1], prefix + good + b'x',
                     pack('<II', 1, 4) + good[:8], pack('<II', 1, 2**32-1) + good):
            reject(tail)

    def test_incomplete_terminal_cannot_submit_a_completed_deal(self):
        wire = b''.join(frame([(0, observation(0))]))
        bad = HEADER.pack(POLICY_MAGIC + 3, 12, 0, 1) + pack('<III', 0, 0, 1)
        done = {}
        d = driver(wire + bad, keep_frame=True, on_complete=done.__setitem__)
        d.receive(0)
        d.send(0, [0])
        self.assertRaises(ValueError, d.receive, 0)
        self.assertIsNone(d.frame)
        self.assertFalse(done)


if __name__ == '__main__':
    unittest.main()
