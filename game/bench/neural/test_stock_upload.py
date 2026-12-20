"""One real shadow boundary with runpy-style driver binding. CPU only."""
from io import BytesIO
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import native
import native_forward
import request_stage
import stock_upload as stock
from test_native_frames import frame
from test_offset_check import LIB, row


def driver(kind, wire):
    pipe = SimpleNamespace(stdin=BytesIO(), stdout=BytesIO(wire))
    jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]
    return kind(pipe, jobs, 384, True, shadow=True, defer_hashes=True)


def wire():
    # One forced pass and one retirement. Refill in a nonascending slot.
    first = frame([(i, row(i % 2)) for i in range(384)])
    second = frame([(384 if i == 9 else i, row(1-i % 2)) for i in range(384)], [(9, 2, 2, 1)])
    return b''.join(first+second)


@unittest.skipUnless(LIB.exists(), 'Build local E819 decoder first')
class StockTests(unittest.TestCase):
    def setUp(self):
        self.runtime = dict(Driver=native.Driver)
        self.forward = native_forward.Forward
        hook = stock.Hook
        self.enterContext(patch.object(stock, 'Hook', lambda decoder, d, pinned: hook(decoder, d)))

    def test_refill_and_recovery_boundaries(self):
        data = wire()
        original = driver(native.Driver, data)
        with stock.upload(self.runtime, LIB) as p:
            d = driver(self.runtime['Driver'], data)
            self.assertIsNot(native_forward.Forward, self.forward)
            for _ in range(2):
                reply = d.receive(0)
                self.assertEqual(reply, original.receive(0))
                self.assertEqual(p.consume(list(reply['batch'])), (384, 1, 1))
                d.send(0, [0]*384)
                original.send(0, [0]*384)
            self.assertEqual(d.trace, original.trace)
            self.assertEqual([h.digest() for h in d.hashes], [h.digest() for h in original.hashes])
            self.assertEqual((p.frames, p.rows), (2, 768))
        self.assertIs(native_forward.Forward, self.forward)
        self.assertIs(self.runtime['Driver'], native.Driver)

    def test_reject_frame_permutation_and_restore_bindings_on_failure(self):
        with self.assertRaisesRegex(ValueError, 'Reordered'):
            with stock.upload(self.runtime, LIB) as p:
                d = driver(self.runtime['Driver'], wire())
                p.consume(d.receive(0)['batch'][::-1])
        self.assertIs(native_forward.Forward, self.forward)
        self.assertIs(self.runtime['Driver'], native.Driver)
        self.assertIsNone(p.pending)

    def test_reject_missing_inference_or_receipt(self):
        with stock.upload(self.runtime, LIB) as p:
            d = driver(self.runtime['Driver'], wire())
            d.receive(0)
            with self.assertRaisesRegex(ValueError, 'Incomplete'):
                p.finish()

    def test_one_pass_keeps_referee_views_and_rebases_only_the_packet(self):
        data = wire()

        def consume(cls):
            actor = cls(LIB)
            d = driver(actor.driver(native.Driver), data)
            actor.hook = request_stage.Hook(actor.index, d)
            packets = []
            for _ in range(2):
                batch = d.receive(0)['batch']
                actor.consume(batch)
                for item, (deal, view) in zip(batch, d._unhashed, strict=True):
                    self.assertIs(view, item['row'])
                    self.assertEqual(item['i'], deal)
                packets.append((actor.hook.packet.numpy().tobytes(), actor.hook.stats, batch))
                d.drain_hashes()
                d.send(0, [0]*384)
            return packets, [h.digest() for h in d.hashes]

        self.assertEqual(consume(stock.Primary), consume(request_stage.OnePass))

    def test_one_pass_rejects_out_of_order_refills_and_missing_active_games(self):
        for missing in (False, True):
            with self.subTest(missing=missing):
                actor = request_stage.OnePass(LIB)
                d = driver(actor.driver(native.Driver), wire())
                actor.hook = request_stage.Hook(actor.index, d)
                if missing:
                    d.active.add(431)
                else:
                    d.started = 1
                with self.assertRaisesRegex(ValueError, 'Missing live deal' if missing else 'refill order'):
                    d.receive(0)
