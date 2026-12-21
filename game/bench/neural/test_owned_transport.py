"""E965. Test handoff with the frozen request path and real Rust decoder."""
from io import BytesIO
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import indexed_batch
from owned_transport import Transfer, adapt


class Ownership(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not (Path('.neural/cloud-stride-e900/inputs.tar.gz').exists()
                and indexed_batch.reference.LIBRARY.is_file()):
            raise unittest.SkipTest('Use E900 operator and E819 decoder')
        cls.original = indexed_batch.frozen().Driver
        cls.candidate = indexed_batch.frozen(transport=adapt).Driver

    def pair(self, wire):
        from compact_packet import Hook
        from stock_upload import Primary
        from test_stock_upload import driver
        actor = Primary(indexed_batch.reference.LIBRARY)
        d = driver(actor.driver(self.candidate), wire)
        channel = Transfer(d, actor)
        actor.hook = Hook(actor.index, d)
        return actor, d, channel

    def test_drain_then_transfer_then_refill(self):
        from descriptor_carry import Frames
        from test_stock_upload import driver, wire
        source, storage = wire(), Frames()
        actor, d, channel = self.pair(source)
        stock = driver(self.original, source)
        for step in range(2):
            batch = d.receive(0)['batch']
            self.assertEqual(batch, stock.receive(0)['batch'])
            packet = actor.hook.packet.numpy().copy()
            borrowed = channel.block
            self.assertFalse(borrowed.flags.writeable)
            self.assertTrue(batch[0]['row'].readonly)
            with self.assertRaises(ValueError):
                channel.receive(BytesIO(), 16, 1, 0)
            with self.assertRaises(ValueError):
                channel.retain(storage)
            actor.consume(batch)
            with self.assertRaises(ValueError):
                channel.retain(storage)
            d.drain_hashes()
            rows = channel.retain(storage)
            with self.assertRaises(ValueError):
                channel.retain(storage)
            self.assertIs(borrowed, storage.frames[-1][0])
            self.assertTrue(all(r.flags.writeable and np.shares_memory(r, borrowed) for r in rows))
            self.assertEqual(storage.frames[-1][1][0, 2], 4+step*8)
            rows[0][2] = 0
            self.assertTrue(np.array_equal(actor.hook.packet.numpy(), packet))
            for current in (stock, d):
                current.send(0, [0]*384)
            self.assertEqual([x.digest() for x in d.hashes], [x.digest() for x in stock.hashes])
        self.assertFalse(np.shares_memory(storage.frames[0][0], storage.frames[1][0]))
        self.assertEqual(storage.frames[0][2][0][2], 0)
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            channel.close()

    def test_short_or_privileged_frame_is_never_released(self):
        from descriptor_carry import Frames
        from test_native_frames import frame
        from test_offset_check import row
        from test_stock_upload import wire
        secret = row(0)[:-2]+b'\0\0'
        leaked = b''.join(frame([(i, secret if i == 0 else row(0)) for i in range(384)]))
        for packet, problem in ((wire()[:40], EOFError), (leaked, ValueError)):
            _, d, channel = self.pair(packet)
            with self.assertRaises(problem):
                d.receive(0)
            with self.assertRaises(ValueError):
                channel.retain(Frames())


if __name__ == '__main__':
    unittest.main()
