"""E983. First 40 unused rounds from the authenticated E978 schedule."""
from hashlib import sha256
import json

START, ROUNDS, MID = 1592, 40, 16
SEEDS = {'tempo-a': (1511, 1511), 'tempo-b': (1523, 1523)}
TABLE = '5a21b2e8c6e0ecfc180c0ce70347f11fea96a9d2bd5e0f12ccf54856870264ff'
REGISTRATIONS = 'f438e87a561034dfac904db3b5d92b1c05fdbdeba793b9e10c475dd713c64b60'
WORKLOAD_BYTES = 16_591_494
WORKLOADS = {f'{job}-{lane}': pin for lane in (0, 1) for job, pin in (
    ('tempo-a', '35c84e6f3e0a0e600ae72c0b5b4366f1ba19a3969c81dd4f2dd1e2369bba2dbc'),
    ('tempo-b', 'f9d87e3df560555a803b7c757e591b48a571c5e187af15901610caa7a40340ac'))}


def table(*, generate=False):
    import credit_registration as rotation
    data = json.loads(rotation.table(generate=generate))
    rows = data['registrations'][:ROUNDS]
    end = max(n for row in rows for pair in row for n in pair) + 1
    raw = json.dumps(dict(decks=data['decks'][:end], registrations=rows),
                     separators=(',', ':'), ensure_ascii=False).encode()+b'\n'
    if rotation.START != START or sha256(raw).hexdigest() != TABLE:
        raise ValueError('Unexpected rate pilot schedule')
    return raw
