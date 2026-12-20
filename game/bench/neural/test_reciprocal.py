"""Only a reciprocal exchange on a matched, independently audited round is valid."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reciprocal as r
from reciprocal_training import verify_exchange


class ReciprocalTests(unittest.TestCase):
    def test_public_schedule_balances_both_seats_within_each_fixture(self):
        self.assertFalse(r.roles(0))
        active = [i for i in range(r.ROUNDS) if r.roles(i)]
        self.assertEqual(active, list(range(1, 72, 3)))
        for j in range(0, len(active), 2):
            first, other = (r.roles(i) for i in active[j:j+2])
            self.assertEqual(first.count('corp'), 216)
            self.assertEqual(first.count('runner'), 216)
            self.assertTrue(all(x != y for x, y in zip(first, other, strict=True)))

    def test_only_valid_paired_receipts_can_release_the_learner(self):
        with TemporaryDirectory() as root:
            parents = ['1'*64, '2'*64]
            entries = []
            # Different game lengths in each direction. Both physical and
            # learned totals are conserved over the pair, not per simulator.
            for slot in range(2):
                home = r.folder(Path(root), slot)
                home.mkdir()
                checks = [dict(deal=i, winner='corp' if slot else 'runner') for i in range(432)]
                offer = dict(binding=r.bind(slot, 1, r.roles(1), parents, checks),
                             receipt=dict(seats=432, rows=500+slot, decisions=30+slot, bytes=500000,
                                          sha256=str(slot)*64),
                             physical_rows=1100+slot, physical_decisions=60+slot)
                entries.append(dict(folder=home, audit=dict(checked=checks), offer=offer,
                                    physical=1100+slot, rows=1101-slot, decisions=61-slot, behavior='a'*64))
            for slot, e in enumerate(entries):
                p = dict(index=1, policies=parents, sent=r.seal(e['offer']),
                         received=r.seal(entries[1-slot]['offer']), rows=e['rows'],
                         decisions=e['decisions'], behavior=e['behavior'])
                e['proof'] = p
                r.write_json(e['folder']/'0001.paired.json', p)
            verify_exchange(entries, 1, parents)
            for k in ('rows', 'decisions', 'physical'):
                altered = deepcopy(entries)
                altered[1][k] += 1
                with self.assertRaises(ValueError):
                    verify_exchange(altered, 1, parents)
            for changed in (parents[::-1], ['1'*64, '3'*64]):
                with self.assertRaises(ValueError):
                    verify_exchange(entries, 1, changed)
            entries[0]['audit']['checked'][0]['winner'] = 'corp'
            with self.assertRaises(ValueError):
                verify_exchange(entries, 1, parents)
