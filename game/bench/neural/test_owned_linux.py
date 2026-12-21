"""E1003. Use the actual E829 indexer on compact frames with a terminal prefix."""
from io import BytesIO
from pathlib import Path
from struct import pack, pack_into
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import owned_linux as bench


def body(deal=7, done=3, *, private=False, steps=2):
    terminals = b''.join(pack('<4I', k, k % 2, steps, 1) for k in range(done))
    row = bytearray(2*(52+33+36))
    pack_into('<5h', row, 0, 1, 1, -1, 0, deal % 2)
    for index in (52+1, 52+32+1):
        pack_into('<h', row, 2*index, 1)
    row[-2:] = b'\0\0' if private else b'\xff\xff'
    return terminals, pack('<II', deal, len(row)//2)+row


class Actor(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not sys.platform.startswith('linux') or not bench.LIBRARY.is_file():
            raise unittest.SkipTest('Use the Linux operator game/ and E829 decoder')
        cls.decode = staticmethod(bench.decoder())

    def make(self, mode='packet', capacity=8192):
        return bench.Pipe(mode, bytearray(capacity), self.decode)

    def test_terminal_prefix_larger_than_packet_metadata_and_reuse(self):
        # Three retired deals use 48 bytes, the single live entry only 36.
        # Check the whole slot and the separately mutable retained action.
        expected = None
        for mode in bench.METHODS.values():
            with self.subTest(mode=mode):
                actor = self.make(mode)
                for deal, n in ((7, 3), (8, 0)):
                    ends, row = body(deal, n)
                    raw = ends+row
                    retired = actor.read(BytesIO(raw), len(raw), 1, n)
                    self.assertEqual(bytes(retired), ends)
                    packet, data, rows = actor.pack()
                    meta = (deal, deal % 2, 4, 1, 1, 121, 1, 0)
                    wanted = pack('<I8i', 1, *meta)+row
                    self.assertEqual(rows, [meta])
                    self.assertEqual(packet, wanted)
                    self.assertEqual(data, row)
                    self.assertTrue(packet.readonly and data.readonly)
                    with self.assertRaises(ValueError):
                        actor.release()
                    private = actor.retain()
                    private[12:14] = b'\0\0'
                    self.assertEqual(packet, wanted)
                    with self.assertRaises(ValueError):
                        actor.read(BytesIO(raw), len(raw), 1, n)
                    actor.release()
                first = actor.frames[0]
                self.assertEqual(first[:4], pack('<I', 7))
                self.assertEqual(first[12:14], b'\0\0')
                if not expected:
                    expected = actor.proof()
                self.assertEqual(actor.proof(), expected)

    def test_malformed_late_prefix_or_hidden_label_is_rejected_before_reuse(self):
        for raw in [b''.join(body(private=True)), b''.join(body(steps=1)),
                    b''.join(body(deal=1)), b''.join(body())+b'xx']:
            actor = self.make()
            actor.read(BytesIO(raw), len(raw), 1, 3)
            with self.assertRaises(ValueError):
                actor.pack()
            with self.assertRaises(ValueError):
                actor.retain()
            self.assertFalse(actor.frames)

    def test_short_frame_and_pool_limit_fail_closed(self):
        raw = b''.join(body())
        for mode in bench.METHODS.values():
            for source, capacity in ((raw[:-1], len(raw)), (raw, len(raw)-1)):
                actor = self.make(mode, capacity)
                with self.assertRaises(ValueError):
                    actor.read(BytesIO(source), len(raw), 1, 3)
                with self.assertRaises(ValueError):
                    actor.proof()


if __name__ == '__main__':
    unittest.main()
