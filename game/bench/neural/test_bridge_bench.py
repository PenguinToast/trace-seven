"""Check the single-batch lifetime and cancellations without a compiler."""
import ctypes as ct
from pathlib import Path
import struct
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bridge_bench import Channel, HEADER


def exchange(callback, payload=b'body', count=1, answers=None):
    packet = HEADER.pack(0, len(payload), count, 0) + payload
    buf, out = ct.create_string_buffer(packet), ct.create_string_buffer(4*count)
    status = callback(buf, len(packet), out, len(out))
    if answers is not None:
        answers.append(out.raw)
    ct.memset(buf, 0, len(packet))
    return status


class BridgeTest(unittest.TestCase):
    def test_lifetime_and_final_empty_body(self):
        answers = []

        def run(raw, length, callback):
            return exchange(callback, answers=answers) or exchange(callback, b'', 0)

        with Channel(run, b'{}') as channel:
            channel.read(16)
            with self.assertRaises(ValueError):
                channel.write(bytes(4))
            body = channel.read(4)
            with self.assertRaises(RuntimeError):
                channel.read(16)
            with self.assertRaises(ValueError):
                channel.write(bytes(8))
            channel.write(struct.pack('<I', 7))
            with self.assertRaises(ValueError):
                channel.write(bytes(4))
            channel.read(16)
            self.assertEqual(channel.read(0), b'')
            self.assertEqual(channel.read(1), b'')
            self.assertEqual(channel.wait(), 0)
            self.assertEqual(body, b'body')
        self.assertEqual(answers, [struct.pack('<I', 7)])

    def test_close_pending_frame_joins_producer(self):
        with Channel(lambda raw, length, callback: exchange(callback), b'{}') as channel:
            channel.read(16)
            channel.read(4)
            with self.assertRaises(RuntimeError):
                channel.close()
        self.assertEqual(channel.poll(), 1)

    def test_producer_failure_never_looks_like_successful_eof(self):
        def malformed(raw, length, callback):
            data = ct.create_string_buffer(HEADER.pack(0, 65536, 0, 0))
            return callback(data, 16, None, 0)

        for run in (malformed, lambda *_: 2):
            with self.subTest(run=run), Channel(run, b'{}') as channel:
                with self.assertRaises(RuntimeError):
                    channel.read(16)
