"""Check E1143 table and workload pins.

Run from operator game/ with Bun on PATH. Use --audit for the full prior
rotation and frozen E859 expander. No training outputs are read or retained.
"""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import age_registration as age
import fresh_registration
import sustain_registration as field


def physical(doc, start=0):
    """Names, format labels and card ordering cannot distinguish physical lists."""
    keys = [(d['identity'], tuple(sorted(d['cards'].items()))) for d in doc['decks']]
    return {(keys[c], keys[r]) for row in doc['registrations'][start:] for c, r in row[:430]}


class SustainRegistration(unittest.TestCase):
    def test_changed_boundary_or_sampler(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            with patch.object(age, 'ROUNDS', 41), self.assertRaisesRegex(ValueError, 'E1115'):
                field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1143'):
                field.table(generate=True)
            sample.assert_called_once_with(2512, 240, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun for the ordinary rotation')
    def test_field_and_independent_python_expansion(self):
        cards = {c['id'] for c in json.loads((HERE.parents[1]/'data/cards.json').read_bytes())}
        self.assertEqual(len(cards), 613)
        raw = field.table(generate=True)
        doc = json.loads(raw)
        decks = doc['decks']
        self.assertEqual((len(doc['registrations']), len(physical(doc))), (240, 103_200))
        self.assertEqual(field.SEEDS, {'sustain-a': (1637, 1657), 'sustain-b': (1663, 1667)})
        labels = [f'{job}-{slot}' for job in field.SEEDS for slot in (0, 1)]
        streams = {k: sha256(b'{"rounds":[') for k in labels}
        pairs_hash = sha256(b'[')
        size = len(b'{"rounds":[]}\n')
        for i, row in enumerate(doc['registrations']):
            self.assertEqual(len(row), 432)
            pairs = [[decks[c], decks[r]] for c, r in row]
            self.assertEqual({k for pair in pairs for d in pair for k in (d['identity'], *d['cards'])}, cards)
            self.assertTrue(all(c['side'] == 'corp' and r['side'] == 'runner'
                                and c['format'] == r['format'] == ('standard' if j < 161 else 'open')
                                for j, (c, r) in enumerate(pairs[:430])))
            self.assertEqual([d['format'] for pair in pairs[430:] for d in pair],
                             ['starter', 'starter', 'boosted', 'boosted'])
            comma = b',' if i else b''
            pairs_hash.update(comma+json.dumps(pairs, separators=(',', ':')).encode())
            suffix = json.dumps(pairs, ensure_ascii=False, separators=(',', ':')).encode()+b'}'
            for key, stream in streams.items():
                header = dict(seed=f'{key}/{i}/0', games=432, parallel=128)
                prefix = json.dumps(header, separators=(',', ':')).encode()[:-1]+b',"pairs":'
                stream.update(comma+prefix+suffix)
            size += len(comma)+len(prefix)+len(suffix)
        pairs_hash.update(b']')
        self.assertEqual(pairs_hash.hexdigest(), field.REGISTRATIONS)
        with patch.object(field, 'table', return_value=raw):
            self.assertEqual(field.fingerprint(), field.REGISTRATIONS)
        self.assertEqual(size, field.WORKLOAD_BYTES)
        for stream in streams.values():
            stream.update(b']}\n')
        self.assertEqual({k: v.hexdigest() for k, v in streams.items()}, field.WORKLOADS)


def early_history():
    """Query physical membership in the pinned E542-E978 rotation, including its pre-E978 sets."""
    import credit_registration as credit
    import subprocess
    cwd, source = credit._rotation()
    anchor = b'  return { rounds, counts }'
    if source.count(anchor) != 1:
        raise ValueError('Missing rotation return')
    # Read the generator's own identity/copy keys after constructing the
    # entire history. Neither the generator nor its returned table is edited.
    probe = b"""
  const later = diverseRotation(START, ROUNDS)
  const output = JSON.stringify({ decks: later.decks, registrations: later.registrations }) + '\\n'
  if (createHash('sha256').update(output).digest('hex') !== 'TABLE') throw Error('Changed Sustain table')
  for (const row of later.registrations) for (const [c, r] of row.slice(0, 430)) {
    const key = pairing([later.decks[c], later.decks[r]])
    if (prior.has(key) || seen.has(key)) throw Error('Repeated pre-E985 pairing')
  }
"""
    probe = (probe.replace(b'START', str(field.START).encode()).replace(b'ROUNDS', str(field.ROUNDS).encode())
             .replace(b'TABLE', field.TABLE.encode()))
    code = b"import {diverseRotation} from './diverse_rotation.ts'\n"+source.replace(anchor, probe+anchor)
    run = subprocess.run(['bun', '--no-env-file', '--no-install', 'run', '-', '--relay', '3', '--arm', 'a'],
                         input=code, cwd=cwd, capture_output=True)
    if run.returncode:
        raise ValueError(run.stderr.decode(errors='replace'))
    counts = json.loads(run.stderr)
    if (sha256(run.stdout).hexdigest() != credit.TABLE or counts['registrations'] != credit.ORDERED_PAIRS
            or counts['start'] + counts['count'] != fresh_registration.BOUNDARY):
        raise ValueError('Changed E978 training history')
    return counts['previousPairs'] + counts['newPairs']


def recent_history(doc):
    """Read every actual post-E978 field using its own pins, including both E1047 arms."""
    import anchor_registration
    import cache_registration
    import context_schedule
    import credit_live_registration
    import placement_registration
    import sweep_registration

    cursor = fresh_registration.BOUNDARY
    played = physical(doc)
    if len(played) != 430*field.ROUNDS:
        raise ValueError('Duplicate E1143 pair')
    history = set()
    for course in (credit_live_registration, anchor_registration, cache_registration,
                   context_schedule, placement_registration, sweep_registration, age):
        if not course.START <= cursor < course.START+course.ROUNDS:
            raise ValueError('Missing historical round')
        rows = physical(json.loads(course.table()), cursor-course.START)
        cursor = course.START+course.ROUNDS
        history.update(rows)
    if cursor != field.START or len(history) != 430*(cursor-fresh_registration.BOUNDARY):
        raise ValueError('Missing ordinary history')
    swapped = physical(json.loads(context_schedule.table('context')))
    if len(swapped) != 430*context_schedule.ROUNDS or played & history or played & swapped:
        raise ValueError('Missing E1047 arm or repeated E1143 pairing')
    return dict(recent=len(history), context=len(swapped), additional=len(swapped-history), sustain=len(played))


def expansion(raw, doc):
    """Use the same E859 expander as E1042, in a private disposable overlay."""
    import context_registration as prior
    from span_window import _bind
    expand = _bind(prior.expand, ROUNDS=field.ROUNDS, LABELS=tuple(field.WORKLOADS))
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()/'overlay'
        folder.mkdir()
        prior.unpack(Path('.neural/cloud-relay-e859').absolute(), folder)
        result = expand(folder, raw, prior.records(doc, field.ROUNDS))
    if result != dict(table=field.TABLE, registrations=field.REGISTRATIONS,
                      workloads={k: [field.WORKLOAD_BYTES, v] for k, v in field.WORKLOADS.items()}):
        raise ValueError('Frozen expander disagrees with E1143 pins')
    return result


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        raw = field.table(generate=True)
        doc = json.loads(raw)
        print(json.dumps(dict(early=early_history(), **recent_history(doc), expanded=expansion(raw, doc))))
    else:
        unittest.main()
