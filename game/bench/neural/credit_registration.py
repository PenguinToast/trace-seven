"""E978. Pin 240 full-pool rounds immediately after the E907 pilot.

The four Credit slots share registrations but have separate chance streams.
Run from game/ with --generate to replay the rotation, or use the pinned
.neural/credit-e978.json cache. No evaluation deals enter this schedule.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess


START, ROUNDS, MID = 1592, 240, 120
SEEDS = {'credit-a': (1487, 1489), 'credit-b': (1493, 1499)}
ROTATION = '0f9cea75285fc076c717bb7e07527a28e22fd941770eb0a1c3ab686aca2d22d7'
# Expanded E907 first 40 rounds, UTF-8 JSON per round as in runner_rotation.
FORECAST_PAIRS = 'c41f2b5e963c52f92b33295be5391123b4534826fd24695c6688cec9c5d310dd'
TABLE = 'fb79d7fbb9e0964f079708ad19145af42d63368edf081ddc9621aa9a255be8da'
ORDERED_PAIRS = 'ee83f9524e9f171d18e1f756aec959ed9ed681ef749f5fadf07dbe74f4cbea77'
REGISTRATIONS = '01490d3e025cee5defcc2256a9b05374107d2119232523531a75c4aa215676cc'
WORKLOAD_BYTES = 99_443_623
WORKLOADS = {
    'credit-a-0': '9773587ae925ab6e13f6ed8e19cde6680c6a6e4c6d9354f51ce70c2d0b4c511e',
    'credit-a-1': 'a1fe5be8588bfadb6b2df930551aba6d87fc2b51557ae06806e4e7d27736cdfc',
    'credit-b-0': 'f4e5e0436859226b4b429c5fa7b8b4478c489166b00a98774774d9d419e730a8',
    'credit-b-1': 'f2689874cd5e43913842987480694067a985999ba83a8f2cc22b7b2f8ae106b3',
}


def _rotation():
    # Running a complete --relay 4 would skip 200 unused rounds and exhaust
    # the generator at round 1862. Reserve exactly the 40 consumed from
    # --relay 3. Keep the prior history, assignment and legality checks intact.
    script = Path(__file__).with_name('offline') / 'runner_rotation.ts'
    code = script.read_bytes().replace(b'\r\n', b'\n')
    anchor = b'  for (let n = 0; n < relay; n++) reserve(length, continuationSeed(n), history[n])'
    if sha256(code).hexdigest() != ROTATION or code.count(anchor) != 1:
        raise ValueError('Changed rotation source')
    reserve = f"\n  reserve(40, continuationSeed(relay), '{FORECAST_PAIRS}')"
    return script.parent, code.replace(anchor, anchor + reserve.encode())


def _generate():
    cwd, code = _rotation()
    result = subprocess.run(['bun', '--no-env-file', '--no-install', 'run', '-',
                             '--relay', '3', '--arm', 'a'], cwd=cwd, input=code,
                            capture_output=True, check=True)
    counts = json.loads(result.stderr)
    expected = dict(arm='a', start=START, count=ROUNDS, prints=613, previousPairs=664_147,
                    newPairs=430 * ROUNDS, distinct=430 * ROUNDS + 2, registrations=ORDERED_PAIRS)
    if any(counts[k] != v for k, v in expected.items()):
        raise ValueError('Changed Credit rotation history or coverage')
    for name, slots in (('standard', 161), ('open', 269)):
        pool = counts['byFormat'][name]
        if (pool['games'] != slots * ROUNDS or pool['newPairs'] != pool['games']
                or pool['repeated'] or pool['inPrior']):
            raise ValueError(f'Changed Credit {name} pair coverage')
    return result.stdout


def table(*, generate=False):
    cache = Path('.neural/credit-e978.json')
    if not generate and cache.is_file():
        if cache.resolve() != cache.absolute():
            raise ValueError('Unexpected Credit registration path')
        raw = cache.read_bytes()
    else:
        raw = _generate()
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed Credit registration table')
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


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--generate', action='store_true')
    args = cli.parse_args()
    registrations = fingerprint(generate=args.generate)
    if registrations != REGISTRATIONS:
        raise ValueError('Changed Credit expanded registrations')
    print(registrations)
