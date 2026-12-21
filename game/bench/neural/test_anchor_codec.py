"""E1010. Determinism, envelope boundaries and strict historical recovery."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zlib

sys.path.append(str(Path(__file__).resolve().parent))
import anchor_codec as codec


class HistoryCodecTests(unittest.TestCase):
    def test_exact_deterministic_replay_across_block_boundary(self):
        for source in (b'', b'["e994",123]', bytes(range(256))*4096, b'x'*(1 << 20)+b'y'):
            with self.subTest(length=len(source)):
                frame = codec.encode(source)
                self.assertEqual(codec.encode(source), frame)
                self.assertEqual(codec.decode(frame), source)

    def test_compressed_limit_is_exclusive_in_both_directions(self):
        frame = codec.encode(b'payload')
        self.assertEqual(codec.MAX_FRAME, 32 << 20)
        with patch.object(codec, 'MAX_FRAME', len(frame)+1):
            self.assertEqual(codec.decode(codec.encode(b'payload')), b'payload')
        with patch.object(codec, 'MAX_FRAME', len(frame)):
            with self.assertRaises(ValueError):
                codec.encode(b'payload')
            with self.assertRaises(ValueError):
                codec.decode(frame)

    def test_expanded_limit_is_inclusive_and_enforced_during_inflate(self):
        self.assertEqual(codec.MAX_PAYLOAD, 96 << 20)
        oversize = codec.encode(b'X'*8192)
        with patch.object(codec, 'MAX_PAYLOAD', 128):
            self.assertEqual(codec.decode(codec.encode(b'X'*128)), b'X'*128)
            with self.assertRaises(ValueError):
                codec.encode(b'X'*129)
            with self.assertRaises(ValueError):
                codec.decode(oversize)
            # A valid checksum and a forged short length must not authorize expansion.
            magic, _, checksum = codec._HEADER.unpack_from(oversize)
            forged = codec._HEADER.pack(magic, 128, checksum) + oversize[codec._HEADER.size:]
            with self.assertRaises(ValueError):
                codec.decode(forged)

    def test_reject_every_single_byte_change_and_truncation(self):
        frame = codec.encode(b'["e994","snapshot"]')
        for i in range(len(frame)):
            with self.subTest(offset=i):
                with self.assertRaises(ValueError):
                    codec.decode(frame[:i])
                with self.assertRaises(ValueError):
                    codec.decode(frame[:i]+bytes([frame[i] ^ 1])+frame[i+1:])
        with self.assertRaises(ValueError):
            codec.decode(frame+b'junk')

    def test_valid_checksum_does_not_allow_trailing_or_incomplete_streams(self):
        data = b'accepted memory'
        body = zlib.compress(data)
        for stream in (body+b'x', body+body, body[:-1], b'bad'):
            with self.subTest(stream=stream), self.assertRaises(ValueError):
                codec.decode(codec._HEADER.pack(codec._MAGIC, len(data), sha256(stream).digest()) + stream)


if __name__ == '__main__':
    unittest.main()
