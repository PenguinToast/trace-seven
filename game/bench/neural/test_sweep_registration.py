"""Reproduce all four E1100 public deal streams without using the worker formatter."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import fresh_registration
import placement_registration
import sweep_registration as field


class SweepRegistration(unittest.TestCase):
    def test_reject_overlap_and_changed_deals(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            with patch.object(placement_registration, 'ROUNDS', 41), self.assertRaisesRegex(ValueError, 'E1056'):
                field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1100'):
                field.table(generate=True)
            sample.assert_called_once_with(2232, 240, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun for the ordinary rotation')
    def test_independent_chance_streams_on_one_physical_field(self):
        cards = {c['id'] for c in json.loads((HERE.parents[1]/'data/cards.json').read_bytes())}
        self.assertEqual(len(cards), 613)
        doc = json.loads(field.table(generate=True))
        decks = doc['decks']
        physical = [(d['identity'], tuple(sorted(d['cards'].items()))) for d in decks]
        played = set()
        labels = [f'{job}-{slot}' for job in ('sweep-a', 'sweep-b') for slot in (0, 1)]
        streams = {k: sha256(b'{"rounds":[') for k in labels}
        pairs_hash = sha256(b'[')
        size = len(b'{"rounds":[]}\n')
        for i, row in enumerate(doc['registrations']):
            self.assertEqual(len(row), 432)
            pairs = [[decks[c], decks[r]] for c, r in row]
            self.assertEqual({k for pair in pairs for d in pair for k in (d['identity'], *d['cards'])}, cards)
            played.update((physical[c], physical[r]) for c, r in row[:430])
            self.assertTrue(all(c['format'] == r['format'] == ('standard' if j < 161 else 'open')
                                for j, (c, r) in enumerate(pairs[:430])))
            comma = b',' if i else b''
            pairs_hash.update(comma+json.dumps(pairs, separators=(',', ':')).encode())
            suffix = json.dumps(pairs, ensure_ascii=False, separators=(',', ':')).encode()+b'}'
            for key, stream in streams.items():
                header = dict(seed=f'{key}/{i}/0', games=432, parallel=128)
                prefix = json.dumps(header, separators=(',', ':')).encode()[:-1]+b',"pairs":'
                stream.update(comma+prefix+suffix)
            size += len(comma)+len(prefix)+len(suffix)
        self.assertEqual((len(doc['registrations']), len(played)), (240, 103_200))
        pairs_hash.update(b']')
        self.assertEqual(pairs_hash.hexdigest(), field.REGISTRATIONS)
        self.assertEqual(size, field.WORKLOAD_BYTES)
        for stream in streams.values():
            stream.update(b']}\n')
        self.assertEqual({k: v.hexdigest() for k, v in streams.items()}, field.WORKLOADS)


if __name__ == '__main__':
    unittest.main()
