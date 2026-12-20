"""Synthetic shadow replays. No model inference, archives or GPU required."""
from contextlib import contextmanager
from hashlib import sha256
from io import BytesIO
from struct import pack, pack_into
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import natural_prefix as prefix
from native import Driver, SEATS
from test_native_frames import frame, observation


def row(seat, marker, actions=2):
    raw = bytearray(observation(seat, board=1, actions=actions))
    pack_into('<h', raw, 10, marker)
    return bytes(raw)


class Shadow:
    """A complete native stream with an unselected lesson and a short deal."""
    shadow = True
    workload = 'fixture'
    spec = dict(games=3, parallel=3, seed='test')

    def __init__(self, games, choices):
        self.checked = []
        self.wire = bytearray()
        for i, game in enumerate(games):
            h = sha256()
            for data, move in zip(game, choices[i], strict=True):
                h.update(pack('<I', len(data))+data+pack('<I', move))
            self.checked.append(dict(deal=i, winner=SEATS[i % 2], steps=len(game), passes=0, digest=h.hexdigest()))
        for k in range(max(map(len, games))+1):
            terminals = [(i, i % 2, k, 0) for i, game in enumerate(games) if len(game) == k]
            rows = [(i, game[k]) for i, game in enumerate(games) if len(game) > k]
            header, body = frame(rows, terminals)
            self.wire += header+body

    @contextmanager
    def __call__(self, command, config, jobs, pool):
        proc = SimpleNamespace(stdout=BytesIO(self.wire), stdin=BytesIO())
        driver = Driver(proc, jobs, 3, True, shadow=True)
        yield driver
        self.trace = driver.trace
        self.digests = [h.hexdigest() for h in driver.hashes]


class PrefixTests(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(prefix, 'SPLIT', 2))
        self.games = [
            [row(0, 1, 1), row(1, 2), row(0, 3), row(1, 4, 1), row(0, 5), row(1, 6)],
            [row(0, 7), row(1, 8), row(0, 9, 1)],
            [row(1, 10), row(1, 11), row(0, 12)],
        ]
        self.moves = [[0, 1, 1, 0, 0, 1], [1, 0, 0], [0, 1, 1]]
        self.received = [[], []]

    def recover(self, sim=None):
        if sim is None:
            sim = Shadow(self.games, self.moves)
        return prefix._reconstruct(sim, self.moves, sim.checked, {0, 1}, 2,
                                   (lambda i, rows: self.received[0].append((i, rows)),
                                    lambda i, rows: self.received[1].append((i, rows))))

    def test_global_cut_keeps_singletons_and_partitions_seats(self):
        result = self.recover()
        self.assertEqual(result['continued'], 1)
        self.assertEqual(result['assigned_too_short'], 1)
        self.assertEqual(result['first_seat'], dict(corp=1, runner=0))
        self.assertEqual(result['singleton_rows'], 2)
        self.assertEqual(self.received[0], [(0, (row(0, 1, 1), row(0, 3)))])
        self.assertEqual(self.received[1], [(0, (row(1, 2), row(1, 4, 1)))])

    def test_future_moves_and_suffix_do_not_change_burn_in(self):
        before = self.recover()
        self.games[0][-1] = row(1, 300)
        self.moves[0][-2:] = [1, 0]
        after = self.recover()
        self.assertEqual(before['prefix_sha256'], after['prefix_sha256'])
        for receipts in self.received:
            self.assertEqual(receipts[0], receipts[1])

    def test_no_publication_on_any_dispute_even_an_excluded_lesson(self):
        for game in (0, 2):
            sim = Shadow(self.games, self.moves)
            sim.checked[game]['digest'] = '0'*64
            with self.assertRaisesRegex(ValueError, 'TS disagreement'):
                self.recover(sim)
        self.assertEqual(self.received, [[], []])

    def test_refuse_changed_transcript_and_illegal_observations(self):
        sim = Shadow(self.games, self.moves)
        self.moves[0][2] = 0
        with self.assertRaisesRegex(ValueError, 'TS disagreement'):
            self.recover(sim)
        self.assertEqual(self.received, [[], []])
        for position, value in ((4, 0), (6, 1), (8, 1), (-2, 0)):
            bad = bytearray(row(0, 1))
            pack_into('<h', bad, position, value)
            with self.assertRaisesRegex(ValueError, 'supervision'):
                prefix._Prefix(True).observe('corp', bytes(bad))

    def test_fixed_assignment_excludes_lessons(self):
        plans = prefix.candidates()
        self.assertEqual(plans, prefix.candidates())
        self.assertEqual(len(plans), 215)
        self.assertTrue(plans <= set(range(430)))


if __name__ == '__main__':
    unittest.main()
