"""Retirement, refill and seat isolation across the compact driver boundary."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from struct import pack_into
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import offset_check
from test_native_frames import frame, observation


LIB = Path(__file__).resolve().parents[2]/'.neural/frame_offsets.dll'


def row(seat):
    raw = bytearray(observation(seat, 1, 1))
    for i in (52+1, 52+32+1):
        pack_into('<h', raw, i*2, 1)
    return bytes(raw)


def open_driver(wire):
    actor = SimpleNamespace(staged=None, games=3, limit=2)
    pipe = SimpleNamespace(stdin=BytesIO(), stdout=BytesIO(wire))
    jobs = [dict(index=i, corp='net', runner='net') for i in range(3)]
    driver = offset_check.primary_driver(actor)(pipe, jobs, 2, True, shadow=True, defer_hashes=True)
    return driver, actor


@unittest.skipUnless(LIB.exists(), 'Build local E819 library first')
class IndexedTests(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(offset_check, 'LIBRARY', LIB))
        hook = offset_check.Hook
        self.enterContext(patch.object(offset_check, 'Hook',
                                      lambda decoder, d, pinned: hook(decoder, d)))

    def test_retired_game_and_forced_pass_do_not_enter_replacement_seat(self):
        a, b = row(0), row(1)
        frames = (frame([(0, a), (1, b)]) + frame([(2, b), (1, a)], [(0, 2, 2, 1)]) +
                  frame([], [(1, 1, 2, 0), (2, 0, 1, 0)]))
        driver, actor = open_driver(b''.join(frames))
        for i, expected in enumerate([[(0, 'corp'), (1, 'runner')], [(2, 'runner'), (1, 'corp')]]):
            response = driver.receive(0)
            self.assertEqual([(r['i'], r['side']) for r in response['batch']], expected)
            if i:
                self.assertEqual(response['results'], [dict(i=0, winner=None, steps=2, forced_passes=1)])
            batch, packet, *_ = actor.staged
            self.assertIs(batch, response['batch'])
            self.assertEqual(packet.nbytes, 4+2*(32+8+len(a)))
            self.assertEqual(int.from_bytes(packet[12:16].numpy().tobytes(), 'little'), 4)
            actor.staged = None
            driver.send(0, [0, 0])
        self.assertEqual(len(driver.receive(0)['results']), 2)
        self.assertIsNone(actor.staged)
        self.assertFalse(driver.active)
        self.assertEqual(driver.remaining, [0])
        for digest, records in zip(driver.hashes, [(a,), (b, a), (b,)], strict=True):
            check = sha256()
            for record in records:
                check.update(len(record).to_bytes(4, 'little')+record+bytes(4))
            self.assertEqual(digest.digest(), check.digest())

    def test_refill_must_be_next_unstarted_deal(self):
        driver, actor = open_driver(b''.join(frame([(0, row(0)), (2, row(1))])))
        with self.assertRaisesRegex(ValueError, 'refill'):
            driver.receive(0)
        self.assertIsNone(actor.staged)
        self.assertFalse(driver.pending)
