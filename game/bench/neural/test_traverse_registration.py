"""E1343. Add --audit from operator game/ for historical and frozen Bun checks."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import ascent_registration
import cadence_registration
import fresh_registration
import reach_registration
import sequence_registration
from span_window import _bind
import stitch_registration
import summit_registration
import test_ascent_registration as ascent
import test_reach_registration as reach
import test_sustain_registration as sustain
import traverse_registration as field
import unroll_registration


def audit():
    raw = field.table(generate=True)
    doc = json.loads(raw)
    early = _bind(sustain.early_history, field=field)()
    history = reach.recent_history(doc)
    played = sustain.physical(doc)
    # Physical registration order differs from GPU dispatch order.
    tail = (reach_registration, stitch_registration, ascent_registration, sequence_registration,
            unroll_registration, summit_registration, cadence_registration)
    later = _bind(ascent.check_suffix, field=field)(played, tail)
    expanded = _bind(sustain.expansion, field=field)(raw, doc)
    return dict(early=early, recent=history['recent']+later, context=history['additional'],
                distinct=len(played), expanded=expanded)


class TraverseRegistration(unittest.TestCase):
    def test_reserve_both_earlier_slices_before_sampling(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            for course in (summit_registration, cadence_registration):
                with patch.object(course, 'ROUNDS', 0), self.assertRaisesRegex(ValueError, 'boundary'):
                    field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1343'):
                field.table(generate=True)
            sample.assert_called_once_with(3992, 240, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun')
    def test_four_streams_all_prints_and_physical_uniqueness(self):
        self.assertEqual(field.SEEDS, {'traverse-a': (2003, 2011), 'traverse-b': (2017, 2039)})
        raw = field.table(generate=True)
        doc = json.loads(raw)
        self.assertEqual((field.MID, len(doc['registrations']), len(sustain.physical(doc))),
                         (120, 240, 103_200))
        with patch.object(field, 'table', return_value=raw):
            self.assertEqual(field.fingerprint(), field.REGISTRATIONS)
        pool = {c['id'] for c in json.loads((HERE.parents[1]/'data/cards.json').read_bytes())}
        self.assertEqual(len(pool), 613)
        formats = ['standard']*161 + ['open']*269 + ['starter', 'boosted']
        decks = doc['decks']
        streams = {f'{job}-{slot}': sha256(b'{"rounds":[') for job in field.SEEDS for slot in (0, 1)}
        size = len(b'{"rounds":[]}\n')
        for i, row in enumerate(doc['registrations']):
            pairs = [[decks[c], decks[r]] for c, r in row]
            self.assertEqual([(a['side'], b['side'], a['format'], b['format']) for a, b in pairs],
                             [('corp', 'runner', fmt, fmt) for fmt in formats])
            self.assertEqual({k for pair in pairs for d in pair for k in (d['identity'], *d['cards'])}, pool)
            tail = json.dumps(pairs, ensure_ascii=False, separators=(',', ':')).encode()+b'}'
            for label, stream in streams.items():
                head = (b',' if i else b'') + (
                    f'{{"seed":"{label}/{i}/0","games":432,"parallel":128,"pairs":').encode()
                stream.update(head+tail)
            size += len(head)+len(tail)
        self.assertEqual(size, field.WORKLOAD_BYTES)
        for stream in streams.values():
            stream.update(b']}\n')
        self.assertEqual({k: stream.hexdigest() for k, stream in streams.items()}, field.WORKLOADS)


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        print(json.dumps(audit()))
    else:
        unittest.main()
