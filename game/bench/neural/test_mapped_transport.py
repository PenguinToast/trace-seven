"""E963. Byte lifetimes, protocol errors and the unmodified TS verdict contract."""
from io import BytesIO
from hashlib import sha256
from pathlib import Path
from struct import pack
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mapped_transport as m


class Mapped(unittest.TestCase):
    @staticmethod
    def game():
        # One card, two legal moves, one chosen action and one forced pass.
        row = pack('<5h', 1, 2, -1, 0, 1) + bytes(2*(52+33+72-6)) + b'\xff\xff'
        action = pack('<I', 1)
        raw = pack('<II', 0, len(row)//2)+row
        end = pack('<4I', 0, 1, 2, 1)
        proof = sha256(pack('<I', len(row))+row+action).hexdigest()
        return raw, end, [dict(deal=0, winner='runner', steps=2, passes=1, digest=proof)]

    def test_next_publication_cannot_change_previous_trajectory(self):
        raw, end, expected = self.game()
        signatures = set()
        for mode in m.MODES.values():
            mapped = mode == 'shared'
            magic = m.MAGIC + m.FLAG*int(mapped)
            wire = BytesIO(m.HEADER.pack(magic, len(raw), 1, 0)+(b'' if mapped else raw)
                           + m.HEADER.pack(magic, len(end), 0, 1)+(b'' if mapped else end))
            shared = bytearray(raw) if mapped else None
            pool = bytearray(len(raw)+len(end)) if mode in ('direct', 'shared') else None

            class Next(BytesIO):
                def flush(self):
                    if mapped:
                        shared[:len(end)] = end

            writer = Next()
            io = m.Transport(mode, wire, writer, pool, shared, 0)
            result = m.checker()(io, io, [[1]], expected, 1)
            self.assertEqual(writer.getvalue(), pack('<I', 1))
            self.assertEqual(result, dict(games=1, steps=2, rows=1, passes=1))
            if mapped:
                shared[:] = bytes(len(shared))
            signatures.add(io.proof())
            self.assertEqual(bytes(io.frames[0]), raw)
            self.assertEqual(bytes(io.frames[1]), end)
            io.frames[0][0] = 2
            self.assertEqual(bytes(io.frames[1]), end)
        self.assertEqual(len(signatures), 1)

    def test_reject_stale_header_truncation_or_hidden_labels(self):
        raw, end, expected = self.game()
        head = m.HEADER.pack(m.MAGIC, len(raw), 1, 0)
        for wire, size, reason in (
            (head+raw, len(raw)-1, 'capacity'),
            (head+raw[:-1], len(raw), 'Short direct'),
            (head+raw[:-2]+b'\0\0', len(raw), 'visible training'),
            (head+raw, len(raw), 'stopped|Short header'),
            (m.HEADER.pack(m.MAGIC+m.FLAG, len(raw), 1, 0), len(raw), 'transport header'),
        ):
            io = m.Transport('direct', BytesIO(wire), BytesIO(), bytearray(size), None, 0)
            with self.assertRaisesRegex(ValueError, reason):
                m.checker()(io, io, [[1]], expected, 1)

    def test_append_has_its_own_protocol_and_retains_each_region(self):
        raw, end, expected = self.game()
        pool = bytearray(raw+end)
        def wire(flag):
            return BytesIO(m.HEADER.pack(m.MAGIC+flag, len(raw), 1, 0)
                           + m.HEADER.pack(m.MAGIC+flag, len(end), 0, 1))

        io = m.Transport('append', wire(2*m.FLAG), BytesIO(), pool, pool, 0)
        m.checker()(io, io, [[1]], expected, 1)
        self.assertEqual([bytes(r) for r in io.frames], [raw, end])
        prior = io.proof()
        pool[8] ^= 1
        self.assertNotEqual(io.proof(), prior)
        self.assertEqual(bytes(io.frames[1]), end)
        with self.assertRaisesRegex(ValueError, 'transport header'):
            m.Transport('append', wire(m.FLAG), BytesIO(), pool, pool, 0).read(16)
        with self.assertRaisesRegex(ValueError, 'Bad transport'):
            m.Transport('append', wire(2*m.FLAG), BytesIO(), pool, pool[:], 0)

    def test_cannot_publish_or_reuse_before_reply(self):
        raw, _, _ = self.game()
        io = m.Transport('ordinary', BytesIO(m.HEADER.pack(m.MAGIC, len(raw), 1, 0)+raw),
                         BytesIO(), None, None, 0)
        io.read(16)
        with self.assertRaisesRegex(ValueError, 'Wrong reply'):
            io.write(bytes(4))
        self.assertTrue(io.read(len(raw)).readonly)
        with self.assertRaisesRegex(ValueError, 'Early'):
            io.read(16)
        with self.assertRaisesRegex(ValueError, 'Wrong reply'):
            io.write(bytes(8))
        with self.assertRaisesRegex(ValueError, 'Partial'):
            io.proof()


if __name__ == '__main__':
    unittest.main()
