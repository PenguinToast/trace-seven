"""Rebuild the paired E1056 schedules independently of the Bun worker."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import context_schedule
import fresh_registration
import placement_registration as field


class PlacementRegistration(unittest.TestCase):
    def test_reject_overlap_or_changed_physical_pairings(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            with patch.object(context_schedule, 'ROUNDS', 41), self.assertRaisesRegex(ValueError, 'E1047'):
                field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1056'):
                field.table(generate=True)
            sample.assert_called_once_with(2192, 40, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun for the offline registration sampler')
    def test_full_pool_and_paired_worker_bytes(self):
        doc = json.loads(field.table(generate=True))
        cards = {c['id'] for c in json.loads((HERE.parents[1]/'data/cards.json').read_bytes())}
        self.assertEqual(len(cards), 613)
        decks = doc['decks']
        physical = [(d['identity'], tuple(sorted(d['cards'].items()))) for d in decks]
        played = set()
        rows = []
        for indices in doc['registrations']:
            self.assertEqual(len(indices), 432)
            # Only the two lesson pairs can repeat across rounds.
            played.update((physical[c], physical[r]) for c, r in indices[:430])
            pairs = [[decks[c], decks[r]] for c, r in indices]
            self.assertEqual({k for pair in pairs for d in pair for k in (d['identity'], *d['cards'])}, cards)
            rows.append(pairs)
        self.assertEqual((len(rows), len(played)), (40, 17_200))
        self.assertEqual(sha256(json.dumps(rows, separators=(',', ':')).encode()).hexdigest(),
                         field.REGISTRATIONS)

        for job in ('placement-a', 'placement-b'):
            rounds = [dict(seed=f'{job}-0/{i}/0', games=432, parallel=128, pairs=pairs)
                      for i, pairs in enumerate(rows)]
            full = json.dumps(dict(rounds=rounds), ensure_ascii=False, separators=(',', ':')).encode()+b'\n'
            self.assertEqual(len(full), field.WORKLOAD_BYTES)
            # native_trial.registration_rounds takes the first and last game after pool checks.
            tiny = [dict(r, games=2, parallel=2, pairs=[r['pairs'][0], r['pairs'][-1]]) for r in rounds[:4]]
            smoke = json.dumps(dict(rounds=tiny)).encode()
            for slot in (0, 1):
                self.assertEqual(sha256(full).hexdigest(), field.WORKLOADS[f'{job}-{slot}'])
                self.assertEqual(sha256(smoke).hexdigest(), field.SMOKE[f'{job}-{slot}'])


if __name__ == '__main__':
    unittest.main()
