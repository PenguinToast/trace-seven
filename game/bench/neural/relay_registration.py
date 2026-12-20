"""E859. Pin the first 240-update continuation past E851.

From game/ use python -IB bench/neural/relay_registration.py --generate
to reproduce the compact table and check the expanded order from scratch.
Without --generate use an existing local cache when available.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess


START, ROUNDS = 1072, 240
TABLE = '1ec931947685203e59a8d141abaeb2a88bd150509acf0a7bc88ebf81d280aa7b'
REGISTRATIONS = 'b94df4113c52a247130b3788a99e41a7e079bb29a32e7ae3d159d52641175f2f'
WORKLOAD_BYTES = 99_457_590
WORKLOADS = {
    'relay-a-0': '16aced64355309ffdd195e44670ae3a22cd961d954abd63de2ccdd09ccfaef4d',
    'relay-a-1': '5689b0cbd6e5049b438236dac522157fdde9abb28eae62ea5bea90dcfc888d90',
    'relay-b-0': '11dbe7cef83801c5ce452d8e4c1b480e398af39fcd5f0bb0b88083df9c5a3def',
    'relay-b-1': '9a1912f896314f6883647a3ef1836936c712f605ef390e35a4472d2d754ac708',
}


def table(*, generate=False):
    cache = Path('.neural/relay-e859.json')
    if not generate and cache.is_file():
        if cache.resolve() != cache.absolute():
            raise ValueError('Unexpected relay registration path')
        raw = cache.read_bytes()
    else:
        script = Path(__file__).with_name('offline')/'runner_rotation.ts'
        raw = subprocess.check_output(['bun', script, '--relay', '1', '--arm', 'a'])
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E859 registration table')
    return raw


def fingerprint(*, generate=False):
    """Expand indexed lists in span_plan.schedule order, one round at a time."""
    data = json.loads(table(generate=generate))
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
    cli.add_argument('--generate', action='store_true')
    args = cli.parse_args()
    registrations = fingerprint(generate=args.generate)
    if registrations != REGISTRATIONS:
        raise ValueError('Changed E859 expanded registrations')
    print(registrations)
