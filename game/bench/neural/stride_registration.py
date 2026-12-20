"""E900. Pin teacher-free Stride rounds 1312–1551 after Relay E859.

From game/ run python -IB bench/neural/stride_registration.py --generate
to replay prior registrations and check the new rotation. Otherwise prefer
the pinned local cache. Standard and Open physical *pairs* are fresh.
Individual lists and the two fixed lessons intentionally recur.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess


START, ROUNDS = 1312, 240
SEEDS = {'stride-a': (1447, 1451), 'stride-b': (1453, 1459)}
TABLE = '6b7694d2eedd2af105b5abe82052b45e11d277db98877caa27b232d7b7fb0ad0'
ORDERED_PAIRS = 'c2291c7f718fde4e088b7430dd157f579db4f9120006d91c2e9e3f1fb3d47603'
REGISTRATIONS = 'fb82b6dcca48316b3cd96ada159bc30919845749ead4580dda1dedbd9fb519ab'
WORKLOAD_BYTES = 99_628_719
WORKLOADS = {
    'stride-a-0': 'e5e5224c2dd365995c24f2376b59202c713e574b30309ffdb78033d3ecb41212',
    'stride-a-1': 'a00c67041faeef07bd1199873070f14d58e52ffe4f00f1c95625d4e9808011cf',
    'stride-b-0': '1cf98a538ca56865e6b5adb05422414374750642ea96de6cd19df6c002ac11c2',
    'stride-b-1': 'eeb2d2e64fd9df51221a740acff97864e71b7739fc0c64a16fbe42101068caf0',
}


def _generate():
    script = Path(__file__).with_name('offline') / 'runner_rotation.ts'
    result = subprocess.run(['bun', '--no-env-file', '--no-install', script,
                             '--relay', '2', '--arm', 'a'], capture_output=True, check=True)
    # runner_rotation replays the pinned prior pairs and checks all 613
    # designs each round. Also bind its history count and format split.
    counts = json.loads(result.stderr)
    expected = dict(arm='a', start=START, count=ROUNDS, prints=613, previousPairs=543_747,
                    newPairs=430 * ROUNDS, distinct=430 * ROUNDS + 2, registrations=ORDERED_PAIRS)
    if any(counts[key] != value for key, value in expected.items()):
        raise ValueError('Changed E900 rotation history or coverage')
    for name, slots in (('standard', 161), ('open', 269)):
        pool = counts['byFormat'][name]
        if (pool['games'] != slots * ROUNDS or pool['newPairs'] != pool['games']
                or pool['repeated'] or pool['inPrior']):
            raise ValueError(f'Changed E900 {name} pair coverage')
    return result.stdout


def table(*, generate=False):
    cache = Path('.neural/stride-e900.json')
    if not generate and cache.is_file():
        if cache.resolve() != cache.absolute():
            raise ValueError('Unexpected stride registration path')
        raw = cache.read_bytes()
    else:
        raw = _generate()
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E900 registration table')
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
        raise ValueError('Changed E900 expanded registrations')
    print(registrations)
