from io import BytesIO
from types import SimpleNamespace
import unittest

import numpy as np

from native import Driver, HEADER, END, ROW, POLICY_MAGIC, PROFILE, initialize


def frame(rows, terminals=()):
    body = b''.join(END.pack(*result) for result in terminals)
    for i, obs in rows:
        body += ROW.pack(i, len(obs)) + obs.tobytes()
    return HEADER.pack(POLICY_MAGIC, len(body), len(rows), len(terminals)) + body


def observation(side):
    row = np.zeros(52+33+36*2, dtype='<i2')
    row[:5] = (1, 2, -1, 0, side)
    row[-1] = -1
    return row


def driver(data):
    process = SimpleNamespace(stdout=BytesIO(data), stdin=BytesIO())
    return Driver(process, [dict(corp='net', runner='past') for _ in range(3)], 2)


class ManualTests(unittest.TestCase):
    def test_old_live_frames_and_compact_transfer_are_rejected(self):
        from unittest.mock import patch

        rows = frame([(0, observation(0)), (1, observation(1))])
        for forced in (False, True):
            legacy = HEADER.pack(0x37545001 + forced, len(rows)-16, 2, 0) + rows[16:]
            d = driver(legacy)
            d.forced_passes = forced
            self.assertRaises(ValueError, d.receive, 0)
            suffix = '-pass' if forced else ''
            old = dict(profile='manual-compact-1' + suffix)
            current = dict(profile=PROFILE + suffix)
            with patch('native.torch.load', return_value=dict(schema=old)):
                args = SimpleNamespace(checkpoint='old.pt', transfer=True)
                self.assertRaises(ValueError, initialize, args, current, 'cpu')

    def test_count_only_non_bypassed_steps_in_trace(self):
        first = frame([(0, observation(0)), (1, observation(1))])
        first = HEADER.pack(POLICY_MAGIC + 1, len(first)-16, 2, 0) + first[16:]
        rows = frame([(2, observation(1)), (1, observation(0))])[16:]
        terminal = END.pack(0, 1, 7) + (6).to_bytes(4, 'little')
        second = HEADER.pack(POLICY_MAGIC + 1, len(terminal)+len(rows), 2, 1) + terminal + rows
        self.assertRaises(ValueError, driver(first).receive, 0)
        d = driver(first + second)
        d.forced_passes = True
        d.receive(0)
        d.send(0, [0, 0])
        self.assertEqual(d.receive(0)['results'], [dict(i=0, winner='runner', steps=7, forced_passes=6)])
        self.assertEqual(d.trace[0], [0])

    def test_route_mixed_seats_and_reused_lane_through_complete_episodes(self):
        corp, runner = observation(0), observation(1)
        d = driver(frame([(0, corp), (1, runner)]) + frame([(2, corp), (1, corp)], [(0, 1, 1)])
                   + frame([], [(1, 0, 2), (2, 1, 1)]))
        first = d.receive(0)['batch']
        self.assertEqual([x['pilot'] for x in first], ['net', 'past'])
        self.assertEqual(first[0]['row'], corp.tobytes())
        self.assertEqual(set(first[0]), {'i', 'side', 'pilot', 'row'})
        self.assertRaises(ValueError, d.send, 0, [0, 2])
        d.send(0, [0, 1])
        second = d.receive(0)
        self.assertEqual([x['i'] for x in second['batch']], [2, 1])
        self.assertEqual(second['results'], [dict(i=0, winner='runner', steps=1)])
        d.send(0, [1, 0])
        self.assertEqual(len(d.receive(0)['results']), 2)
        self.assertEqual(d.trace, [[0], [1, 0], [1]])
        self.assertEqual(d.remaining, [0])

    def test_reject_labels_duplicate_deals_and_truncated_episodes(self):
        corp, runner = observation(0), observation(1)
        for index in (2, 3, -1):
            bad = corp.copy()
            bad[index] += 1
            self.assertRaises(ValueError, driver(frame([(0, bad), (1, runner)])).receive, 0)
        self.assertRaises(ValueError, driver(frame([(0, corp), (0, runner)])).receive, 0)
        d = driver(frame([(0, corp), (1, runner)]) + frame([(2, corp), (1, runner)], [(0, 0, 2)]))
        d.receive(0)
        d.send(0, [0, 0])
        self.assertRaises(ValueError, d.receive, 0)
