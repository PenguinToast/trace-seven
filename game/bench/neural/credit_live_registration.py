"""E991. Consume E987's 200 unused plus 40 new full-pool rounds."""
from hashlib import sha256
import json


START, ROUNDS, MID = 1632, 240, 120
SEEDS = {'credit-a': (1487, 1489), 'credit-b': (1493, 1499)}
TABLE = 'a896b7a975538482cf44d3a1385b7aaeafc7be7f68b5caeb98226f956e633688'
REGISTRATIONS = '0d324f5d067fd4e9f261fb09cad15178fe321be2f804148cb48a9d17f83aeff7'
WORKLOAD_BYTES = 99_427_026
WORKLOADS = {
    'credit-a-0': '80a3eed4065ee02a6b08d01b2ffccbe68ae13f9a7cbd59dbf99892aacbd1417c',
    'credit-a-1': '487492027876a6f2f40dd3e498aed7d97189ce7b0d5e85b31f2e1b440d72ec0d',
    'credit-b-0': 'c1ea21088b0d631314af8d60d2c7e7258370946e736f72621a2ada8f759aedab',
    'credit-b-1': 'b251eb335a79f9cfcdabb8e9d134385730b4d19a6b98f41718d27b222a3808b6',
}


def table(*, generate=False):
    # Only the operator generates registrations. Never import the sampler
    # or load the retired proposal from a training child.
    import fresh_registration
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E987 registrations')
    return raw


def fingerprint(*, generate=False):
    """Match span_plan.schedule's Unicode escaping and ordered pairs."""
    data = json.loads(table(generate=generate))
    decks = [json.dumps(d, separators=(',', ':')).encode() for d in data['decks']]
    h = sha256(b'[')
    for i, row in enumerate(data['registrations']):
        if i:
            h.update(b',')
        h.update(b'[' + b','.join(b'[' + decks[c] + b',' + decks[r] + b']' for c, r in row) + b']')
    h.update(b']')
    return h.hexdigest()
