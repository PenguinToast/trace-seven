"""E1165. Match the lower-rate lanes and reproduce the paired worker schedules."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import lag_parents as parents
import lag_registration as field
import lag_rule
import sweep_registration as sweep
import fresh_registration
import sustain_registration as prior


class LagOrigins(unittest.TestCase):
    def test_both_arms_use_the_same_lower_rate_parent(self):
        for slot, job in enumerate(('lag-a', 'lag-b')):
            old = 'sweep-'+job[-1]
            expected = (old, slot, sweep.SEEDS[old][slot], sweep.WORKLOADS[f'{old}-{slot}'])
            self.assertEqual(parents.STREAMS[job], expected)
            self.assertEqual(field.TREATMENT[job], 1-slot)
            origin = '.neural/study/sweep-b/lane1.pt' if slot else '.neural/sweep-a/scratch.pt'
            for lane in parents.LANES:
                self.assertEqual(parents._source(old, lane), origin)
                self.assertEqual(parents._source(job, lane), f'.neural/{job}/scratch.pt')
                args = SimpleNamespace(output=Path(job)/lane, seed=field.SEEDS[job][0])
                record = dict(rate=3e-6, parent=dict(rate=3e-6))
                with patch.object(parents, '_restore') as restore:
                    parents.restore(None, None, None, args, record)
                    with patch.object(lag_rule, 'rate', return_value=6e-6), self.assertRaises(ValueError):
                        parents.restore(None, None, None, args, record)
                    with patch.dict(record['parent'], rate=6e-6), self.assertRaises(ValueError):
                        parents.restore(None, None, None, args, record)
                    restore.assert_called_once()

    def test_changed_boundary_or_sampler_rejected(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            with patch.object(prior, 'ROUNDS', 241), self.assertRaisesRegex(ValueError, 'E1148'):
                field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1165'):
                field.table(generate=True)
            sample.assert_called_once_with(2752, 40, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun for the ordinary rotation')
    def test_full_pool_and_identical_chance_stream_within_each_job(self):
        cards = {c['id'] for c in json.loads((HERE.parents[1]/'data/cards.json').read_bytes())}
        self.assertEqual(len(cards), 613)
        doc = json.loads(field.table(generate=True))
        decks = doc['decks']
        physical = [(d['identity'], tuple(sorted(d['cards'].items()))) for d in decks]
        played, rows = set(), []
        for indices in doc['registrations']:
            self.assertEqual(len(indices), 432)
            played.update((physical[c], physical[r]) for c, r in indices[:430])
            pairs = [[decks[c], decks[r]] for c, r in indices]
            self.assertEqual({k for pair in pairs for d in pair for k in (d['identity'], *d['cards'])}, cards)
            rows.append(pairs)
        self.assertEqual((len(rows), len(played)), (40, 17_200))
        self.assertEqual(sha256(json.dumps(rows, separators=(',', ':')).encode()).hexdigest(), field.REGISTRATIONS)
        for job in field.SEEDS:
            rounds = [dict(seed=f'{job}-0/{i}/0', games=432, parallel=128, pairs=pairs)
                      for i, pairs in enumerate(rows)]
            full = json.dumps(dict(rounds=rounds), ensure_ascii=False, separators=(',', ':')).encode()+b'\n'
            self.assertEqual(len(full), field.WORKLOAD_BYTES)
            tiny = [dict(r, games=2, parallel=2, pairs=[r['pairs'][0], r['pairs'][-1]]) for r in rounds[:4]]
            smoke = json.dumps(dict(rounds=tiny)).encode()
            for slot in (0, 1):
                self.assertEqual(sha256(full).hexdigest(), field.WORKLOADS[f'{job}-{slot}'])
                self.assertEqual(sha256(smoke).hexdigest(), field.SMOKE[f'{job}-{slot}'])


if __name__ == '__main__':
    unittest.main()
