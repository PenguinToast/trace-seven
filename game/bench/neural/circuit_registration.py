"""E851. The full rotation starts at absolute round 832.

Slice with a zero-based offset into the sealed table. A slice does not rerun
opponent selection or create a fresh chance namespace. Its consumer must pin
the generated workload for each new seed and length.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess


START, ROUNDS = 832, 240
TABLE = 'c498ec90b8b2117a455bb58b0f05df5e390ef309a42f355188054abbb83d7205'
REGISTRATIONS = '2e0c8d60a2f7ecb51cee291e8ee2fab4806e9d1bce4eabf7cbaae9f32559c2e7'
WORKLOAD_BYTES = 99_542_560
WORKLOADS = {
    'circuit-a-0': 'fcb65a3977b62c96569b19de6357556e0cb3a2078bd2977dd132d300a304cc12',
    'circuit-a-1': 'ea9dd386a12913b27df5a221140673f869321b220489c65d34160ff9a73b0b52',
    'circuit-b-0': 'ecab07420f47084ed73b7d67a58c91addb5d3e5115c8a67d4478e0775ae5cc0a',
    'circuit-b-1': 'f4b839f8367f0cc6dcf85919ab3a01efcfb2d72da6b5c72967c3a971e6c246ed',
}


def table(offset=0, length=None):
    if type(offset) is not int or not 0 <= offset < ROUNDS:
        raise ValueError('Invalid circuit offset')
    if length is None:
        length = ROUNDS - offset
    if type(length) is not int or not 1 <= length <= ROUNDS - offset:
        raise ValueError('Invalid circuit length')
    cache = Path('.neural/circuit-e851.json')
    if cache.is_file():
        if cache.resolve() != cache.absolute():
            raise ValueError('Unexpected E851 registration path')
        raw = cache.read_bytes()
    else:
        script = Path(__file__).with_name('offline')/'runner_rotation.ts'
        raw = subprocess.check_output(['bun', script, '--circuit', '--arm', 'a'])
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E851 registration table')
    if length == ROUNDS:
        return raw

    # Reindex the referenced decks in first-use order, as in runner_rotation.
    data = json.loads(raw)
    rows = data['registrations'][offset:offset+length]
    indices = dict.fromkeys(i for row in rows for pair in row for i in pair)
    remap = {old: new for new, old in enumerate(indices)}
    part = dict(decks=[data['decks'][i] for i in indices],
                registrations=[[[remap[c], remap[r]] for c, r in row] for row in rows])
    return json.dumps(part, separators=(',', ':'), ensure_ascii=False).encode() + b'\n'


def fingerprint(offset=0, length=None):
    """Match span_plan.schedule's ASCII JSON digest, expanding one round at a time."""
    data = json.loads(table(offset, length))
    decks = [json.dumps(d, separators=(',', ':')).encode() for d in data['decks']]
    h = sha256(b'[')
    for i, row in enumerate(data['registrations']):
        if i:
            h.update(b',')
        h.update(b'[' + b','.join(b'[' + decks[c] + b',' + decks[r] + b']' for c, r in row) + b']')
    h.update(b']')
    return h.hexdigest()


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--offset', type=int, default=0)
    cli.add_argument('--length', type=int)
    args = cli.parse_args()
    registrations = fingerprint(args.offset, args.length)
    if not args.offset and args.length in (None, ROUNDS) and registrations != REGISTRATIONS:
        raise ValueError('Changed E851 expanded registrations')
    print(registrations)
