"""E1239. From operator game/ run with --audit for historical and frozen Bun checks."""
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
import reach_registration as field
import response_plan
import grow_registration
from span_window import _bind
import test_sustain_registration as prior

# E1189 signed response schedule, independently of which jobs have run.
RESPONSE_TABLE = '8747d227262dc0dfb76d4e249e117fae76e4bc082d243ede59d8643cff1982ca'


class ReachRegistration(unittest.TestCase):
    def test_continue_after_grow_and_reject_changed_rotation(self):
        with patch.object(fresh_registration, 'table', return_value=b'changed') as sample:
            with patch.object(grow_registration, 'ROUNDS', 241), self.assertRaisesRegex(ValueError, 'E1201'):
                field.table()
            sample.assert_not_called()
            with self.assertRaisesRegex(ValueError, 'E1239'):
                field.table(generate=True)
            sample.assert_called_once_with(3112, 240, generate=True)

    @unittest.skipUnless(shutil.which('bun'), 'Requires Bun for the ordinary rotation')
    def test_shared_registration_field_and_independent_chance_streams(self):
        raw = field.table(generate=True)
        doc = json.loads(raw)
        self.assertEqual((len(doc['registrations']), len(prior.physical(doc))), (240, 103_200))
        self.assertEqual(field.SEEDS, {'reach-a': (1787, 1789), 'reach-b': (1801, 1811)})
        self.assertEqual(set(field.WORKLOADS), {f'{job}-{i}' for job in field.SEEDS for i in (0, 1)})
        with patch.object(field, 'table', return_value=raw):
            self.assertEqual(field.fingerprint(), field.REGISTRATIONS)
        cards = {c['id'] for c in json.loads((HERE.parents[1]/'data/cards.json').read_bytes())}
        self.assertEqual(len(cards), 613)
        decks = doc['decks']
        streams = {k: sha256(b'{"rounds":[') for k in field.WORKLOADS}
        size = len(b'{"rounds":[]}\n')
        for i, row in enumerate(doc['registrations']):
            pairs = [[decks[c], decks[r]] for c, r in row]
            self.assertEqual(len(pairs), 432)
            self.assertEqual({k for pair in pairs for d in pair for k in (d['identity'], *d['cards'])}, cards)
            formats = ['standard']*161 + ['open']*269 + ['starter', 'boosted']
            self.assertEqual([(a['side'], b['side'], a['format'], b['format']) for a, b in pairs],
                             [('corp', 'runner', fmt, fmt) for fmt in formats])
            tail = json.dumps(pairs, ensure_ascii=False, separators=(',', ':')).encode()+b'}'
            for label, stream in streams.items():
                head = (b',' if i else b'') + (
                    f'{{"seed":"{label}/{i}/0","games":432,"parallel":128,"pairs":').encode()
                stream.update(head+tail)
            size += len(head)+len(tail)
        self.assertEqual(size, field.WORKLOAD_BYTES)
        for stream in streams.values():
            stream.update(b']}\n')
        self.assertEqual({k: v.hexdigest() for k, v in streams.items()}, field.WORKLOADS)


def recent_history(doc):
    """Extend the E1143 check through the reserved response and Grow."""
    import age_registration
    import anchor_registration
    import cache_registration
    import context_schedule
    import credit_live_registration
    import lag_registration
    import placement_registration
    import route_registration
    import sustain_registration
    import sweep_registration

    cursor = fresh_registration.BOUNDARY
    history = set()
    for course in (credit_live_registration, anchor_registration, cache_registration, context_schedule,
                   placement_registration, sweep_registration, age_registration, sustain_registration,
                   lag_registration, route_registration, response_plan, grow_registration):
        if not course.START <= cursor < course.START + course.ROUNDS:
            raise ValueError('Gap in recent rotation')
        if course is response_plan:
            raw = fresh_registration.table(cursor, course.ROUNDS)
            if sha256(raw).hexdigest() != RESPONSE_TABLE:
                raise ValueError('Changed E1186 rotation')
        else:
            raw = course.table()
        history.update(prior.physical(json.loads(raw), cursor-course.START))
        cursor = course.START + course.ROUNDS
    if cursor != field.START or len(history) != 430*(cursor-fresh_registration.BOUNDARY):
        raise ValueError('Incomplete history')
    swapped = prior.physical(json.loads(context_schedule.table('context')))
    played = prior.physical(doc)
    if (len(swapped) != 430*context_schedule.ROUNDS or len(played) != 430*field.ROUNDS
            or played & history or played & swapped):
        raise ValueError('Duplicate Reach or historical pairing')
    return dict(recent=len(history), context=len(swapped), additional=len(swapped-history), reach=len(played))


def audit():
    raw = field.table(generate=True)
    doc = json.loads(raw)
    early = _bind(prior.early_history, field=field)()
    history = recent_history(doc)
    expanded = _bind(prior.expansion, field=field)(raw, doc)
    return dict(early=early, **history, expanded=expanded)


if __name__ == '__main__':
    if sys.argv[1:] == ['--audit']:
        print(json.dumps(audit()))
    else:
        unittest.main()
