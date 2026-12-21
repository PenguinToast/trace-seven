"""E995. Authentic seat streams and refill ownership across a hot graph reuse."""
import random
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import owned_direct as replay


class Routing(unittest.TestCase):
    def test_order_independent_draws_use_the_external_index_and_both_seeds(self):
        streams = {}
        jobs = [dict(index=47), dict(index=9)]
        first, other, third = (0, 'runner'), (0, 'corp'), (1, 'runner')
        replay.prepare([first, other], streams, 1327, 'frontier-a-0/4/0', jobs)
        # Fix the exact serialized key. Even an alternate separator or a
        # synthetic seed yields the wrong inference-time 24-bit draws.
        expected = random.Random('[1327, "frontier-a-0/4/0", 47, "runner"]')
        self.assertEqual(streams[first].getrandbits(24), expected.getrandbits(24))
        streams[other].getrandbits(24)
        replay.prepare([third, other, first], streams, 1327, 'frontier-a-0/4/0', jobs)
        self.assertEqual(streams[first].getrandbits(24), expected.getrandbits(24))
        self.assertEqual(streams[third].getrandbits(24),
                         random.Random('[1327, "frontier-a-0/4/0", 9, "runner"]').getrandbits(24))

    @unittest.skipUnless(Path('.neural/cloud-stride-e900/inputs.tar.gz').is_file()
                         and replay.ref.LIBRARY.is_file(), 'Operator E900 and E819 decoder fixtures')
    def test_deferred_receipt_owns_distinct_rows_after_a_refill(self):
        from compact_packet import Hook
        from descriptor_carry import Frames
        from test_stock_upload import driver, wire

        api = replay.frozen(transport=replay.adapt)
        actor = replay.combined()(replay.ref.LIBRARY)
        data = wire()
        d, control = driver(actor.driver(api.Driver), data), driver(api.Driver, data)
        channel = replay.Transfer(d, actor)
        actor.hook = Hook(actor.index, d)
        streams, seen, store = {}, set(), Frames()
        for turn in range(2):
            frame = d.receive(0)['batch']
            batch = control.receive(0)['batch']
            with self.assertRaises(ValueError):
                channel.retain(store)
            seats, rows, _, fallback, *_ = replay.dispatch(
                frame, actor, d, store, channel, api, streams, 1373, 'frontier-b-1/5/0', turn, seen)
            self.assertEqual(fallback, None if turn else batch)
            self.assertEqual(seats, [(x['i'], x['side']) for x in batch])
            self.assertEqual(store.frames[-1][1][0, 2], 4+turn*8)
            self.assertEqual((actor.rows, actor.frames), ((turn+1)*384, turn+1))
            self.assertEqual(rows[9].tobytes(), batch[9]['row'])
            rows[9][2] = 0
            for stream in (d, control):
                stream.send(0, [0]*384)
            self.assertEqual([h.digest() for h in d.hashes], [h.digest() for h in control.hashes])
        self.assertEqual(store.frames[0][2][9][2], 0)
        self.assertEqual([int(meta[9, 0]) for _, meta, _ in store.frames], [9, 384])
        self.assertIsNot(store.frames[0][0], store.frames[1][0])


if __name__ == '__main__':
    unittest.main()
