"""Differential checks for the per-deal registration wire cache."""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from struct import pack
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lists_wire import MAGIC_OFFSET, Registrations
from native import Driver, HEADER, Manual, POLICY_LIMIT, POLICY_MAGIC, ROW


def observation(deal, side, *, extra=0, moves=3):
    zones = [1]*(deal+1) + [2, 2, 3, 4] + [5]*extra
    b = len(zones)
    row = np.zeros(52+33*b+36*moves, dtype='<i2')
    row[:6] = b, moves, -1, 0, side, 7+extra
    board = row[52:52+32*b].reshape(b, 32)
    board[:, 0] = np.arange(1, b+1)+deal*20
    board[:, 1] = zones
    board[:, 4] = 1
    board[0, 4] = 3
    board[deal+3, 9] = extra  # live identity counters can change
    row[52+32*b:-b] = np.arange(36*moves)+side
    row[-b:] = -1
    return row.tobytes()


def frame(rows, terminals=(), *, compressed=True, magic=POLICY_MAGIC+3+28):
    body = b''.join(pack('<4I', *t) for t in terminals)
    for deal, data, repeat in rows:
        body += ROW.pack(deal, len(data)//2)
        body += data[:104]+data[104+64*(deal+3):] if compressed and repeat else data
    return HEADER.pack(magic + compressed*MAGIC_OFFSET, len(body), len(rows), len(terminals)) + body


def driver(data, **options):
    proc = SimpleNamespace(stdout=BytesIO(data), stdin=BytesIO())
    jobs = [dict(index=i+10, corp='net', runner='past') for i in range(3)]
    return Driver(proc, jobs, 2, True, shadow=True, live_ice=True, subroutines=True,
                  captions=True, run_history=True, access_links=True, current_links=True, **options)


class ListsTest(unittest.TestCase):
    def test_full_deal_replay_matches_wire_and_hashes_across_seat_change_and_refill(self):
        frames = [
            ([(0, observation(0, 0), False), (1, observation(1, 1), False)], []),
            ([(1, observation(1, 0, extra=2), True),
              (0, observation(0, 1, extra=1, moves=1), True)], []),
            ([(2, observation(2, 1), False), (1, observation(1, 0), True)], [(0, 2, 4, 2)]),
            ([], [(2, 1, 1, 0), (1, 0, 8, 5)]),
        ]

        def collect(compressed, defer):
            events = {}
            data = b''.join(frame(*f, compressed=compressed) for f in frames)
            d = driver(data, lists_wire=compressed, defer_hashes=defer, on_complete=events.__setitem__)
            results = []
            for (rows, _), moves in zip(frames, ([0, 1], [2, 0], [1, 2], []), strict=True):
                result = d.receive(0)
                self.assertIsNone(d.frame)
                batch = result['batch']
                self.assertEqual([item['row'] for item in batch], [r[1] for r in rows])
                self.assertTrue(all(type(item['row']) is bytes for item in batch))
                results.append(result)
                if moves:
                    if defer and len(results) == 2:
                        d.drain_hashes()
                    d.send(0, moves)
            self.assertEqual(events, {12: [1], 11: [1, 2, 2]})
            if compressed:
                self.assertFalse(d.registrations._prefix)
            return results, [h.digest() for h in d.hashes], d.trace, d.process.stdin.getvalue()

        expected = collect(False, False)
        self.assertEqual(MAGIC_OFFSET, 0x10000)
        for defer in (False, True):
            self.assertEqual(collect(True, defer), expected)

    def test_prefix_must_be_static_ordered_public_and_owned(self):
        raw = observation(0, 0)
        for col, change in ((0, 0), (1, 2), (4, 0), (6, 1), (20, 7), (31, 1), (33, 3),
                            (65, 1), (97, 4)):
            data = bytearray(raw)
            data[104+2*col:106+2*col] = pack('<h', change)
            with self.subTest(col=col), self.assertRaises(ValueError):
                Registrations().read(data, 0, 0, len(raw)//2)
        cache = Registrations()
        source = bytearray(b'head'+raw+b'tail')
        data, offset = cache.read(memoryview(source), 4, 0, len(raw)//2)
        self.assertEqual(offset, 4+len(raw))
        source.clear()  # no memoryview of this frame may escape
        self.assertEqual(data, raw)
        small = raw[:104]+raw[104+3*64:]
        self.assertEqual(cache.read(small, 0, 0, len(raw)//2), (raw, len(small)))
        for payload in (raw, small[:-1]):
            with self.assertRaises(ValueError):
                cache.read(payload, 0, 0, len(raw)//2)
        cache.retire(0)
        with self.assertRaises(ValueError):
            cache.read(small, 0, 0, len(raw)//2)

    def test_no_downgrade_corrupt_labels_or_unexpected_full_second_row(self):
        first = [(0, observation(0, 1), False), (1, observation(1, 0), False)]
        # Split replay-policy shards build Driver directly. They must stay on
        # the original format even if their parent exports the experiment.
        with patch.dict('os.environ', TRACE7_WIRE_LISTS='1'):
            d = driver(frame(first, compressed=False))
            self.assertIsNone(d.registrations)
            self.assertEqual(len(d.receive(0)['batch']), 2)
        for opt in (False, True):
            d = driver(frame(first, compressed=not opt), lists_wire=opt)
            with self.assertRaisesRegex(ValueError, 'header'):
                d.receive(0)
        for data, repeat in ((observation(1, 0)[:-2]+b'\0\0', True), (observation(1, 0), False)):
            d = driver(frame(first)+frame([(0, observation(0, 0), True), (1, data, repeat)]),
                       lists_wire=True, defer_hashes=True)
            d.receive(0)
            d.send(0, [0, 1])
            before = [h.digest() for h in d.hashes]
            with self.assertRaises(ValueError):
                d.receive(0)
            d.drain_hashes()
            self.assertEqual([h.digest() for h in d.hashes], before)
        for bad in ({}, dict(shadow=True, audit=True), dict(shadow=True, keep_frame=True)):
            with self.assertRaises(ValueError):
                Driver(None, [], 1, lists_wire=True, **bad)

    def test_manual_flag_only_controls_rust_shadow_never_ts_retries(self):
        job = [dict(index=0, corp='net', runner='net')]
        config = dict(version=2, seed='lists', maxSteps=POLICY_LIMIT, parallel=1)
        for env, shadow, reference, retry in (
                ('1', True, False, None), ('0', True, False, None), ('1', False, False, None),
                ('1', False, True, None), ('1', False, True, [0])):
            spec = dict(seed='lists', games=1, parallel=1, forced_passes=True, ordinals=retry)
            with (patch.dict('os.environ', TRACE7_WIRE_LISTS=env), patch('native.subprocess.Popen') as launch,
                  patch.object(Path, 'read_bytes', return_value=json.dumps(spec).encode())):
                enabled = shadow and env == '1'
                opts = dict(compressed=enabled, magic=POLICY_MAGIC+2*shadow+1)
                raw = observation(0, 0)
                wire = frame([(0, raw, False)], **opts)+frame([], [(0, 0, 1, 0)], **opts)
                proc = launch.return_value.__enter__.return_value
                proc.stdout, proc.stdin = BytesIO(wire), BytesIO()
                proc.poll.return_value = proc.wait.return_value = 0
                sim = Manual(Path('unused.json'), 'sim', reference, shadow=shadow, retry=retry)
                with sim(['bun', 'unused'], config, job, None) as d:
                    self.assertEqual(d.registrations is not None, enabled)
                    self.assertEqual(d.receive(0)['batch'][0]['row'], raw)
                    d.send(0, [0])
                    self.assertEqual(d.receive(0)['results'][0]['winner'], 'corp')
                if shadow or retry:
                    self.assertEqual(sim.digests, [sha256(pack('<I', len(raw))+raw+bytes(4)).hexdigest()])


if __name__ == '__main__':
    unittest.main()
