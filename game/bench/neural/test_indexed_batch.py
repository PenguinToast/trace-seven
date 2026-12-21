"""E929. Check indexed frame identity, rejected requests and deferred hash lifetime."""
from copy import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import indexed_batch as bench


class TestIndexedBatch(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not bench.reference.LIBRARY.exists():
            raise unittest.SkipTest('Use the operator game directory with the E819 decoder')
        bench.reference.limit()
        import torch
        from compact_packet import HEADER
        from stock_upload import Primary

        torch.set_num_threads(1)
        bench.require(not torch.cuda.is_available(), 'CPU only')
        cls.Primary = bench.direct(Primary, torch, HEADER)

    def pair(self, wire):
        import native
        from compact_packet import Hook
        from test_stock_upload import driver

        actor = self.Primary(bench.reference.LIBRARY)
        d = driver(actor.driver(native.Driver), wire)
        actor.hook = Hook(actor.index, d)
        return actor, d

    def test_refill_fallback_and_implicit_drain(self):
        import native
        from test_stock_upload import driver, wire
        data = wire()
        ordinary = driver(native.Driver, data)
        actor, d = self.pair(data)
        for i in range(2):
            batch = d.receive(0)['batch']
            original = ordinary.receive(0)['batch']
            self.assertEqual(batch.legacy(), original)
            self.assertEqual(batch.seats(), [(x['i'], x['side']) for x in original])
            self.assertFalse(batch.rows.flags.writeable)
            with self.assertRaises(ValueError):
                actor.consume(copy(batch))
            with self.assertRaises(RuntimeError):
                d.receive(0)
            self.assertEqual(actor.consume(batch), (384, 1, 1))
            with self.assertRaises(ValueError):
                d.send(0, [1]*384)
            if i == 0:
                d.drain_hashes()
            for stream in (ordinary, d):
                stream.send(0, [0]*384)
            with self.assertRaises(ValueError):
                batch.drain(d)
            with self.assertRaises(ValueError):
                batch.legacy()
            self.assertEqual([h.digest() for h in d.hashes], [h.digest() for h in ordinary.hashes])
            self.assertEqual(d.trace, ordinary.trace)

    def test_reject_wrong_refill_missing_duplicate_and_privileged_rows(self):
        from test_native_frames import frame
        from test_offset_check import row
        good = [(i, row(i % 2)) for i in range(384)]
        for name, entries in (
            ('out of order', good[1:2]+good[:1]+good[2:]),
            ('missing', good),
            ('duplicate', good[:-1]+good[:1]),
            ('label', good[:-1]+[(383, row(0)[:-2]+b'\0\0')]),
        ):
            with self.subTest(name=name):
                actor, d = self.pair(b''.join(frame(entries)))
                if name == 'missing':
                    d.active.add(431)
                with self.assertRaises(ValueError):
                    d.receive(0)
                self.assertIsNone(actor.pending)
                self.assertFalse(d.pending or d._unhashed)


if __name__ == '__main__':
    unittest.main()
