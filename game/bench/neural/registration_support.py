"""E1030. Do the E1018 development registrations have direct self-play support?

Windows operator game directory, CPU only, Python -IB registration_support.py
with CUDA_VISIBLE_DEVICES=-1. Read only the frozen development registrations
and the three pinned training schedules. Emit aggregate counts. Do not use
any evaluation list or diagnostic here to generate training positions.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import credit_live_registration
import relay_registration
import stride_registration


ROOT = Path('.neural')
SOURCES = 'e1c3d343b2ec7ef7d7fce4ba3c2d7bebd86d8bfa0e4626c0f5208d487fa43504'
BUN = 'cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244'
# Canonical family, identity and list keys from both E859, E900 and E991
# lane0-0 development grids. All six agreed. No result files needed here.
GRID = '524329421a78486b1cade4fe96839c3dfffd585ab4d47d9fa74ba2640ad0d123'
SIDES = ('corp', 'runner')


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()).hexdigest()


def development():
    source = ROOT/'relay-field-e859/.neural/bounded-ab-source'
    files = {p.relative_to(source).as_posix(): sha256(regular(p).read_bytes()).hexdigest()
             for p in source.rglob('*') if p.is_file() and p.suffix != '.py'}
    exe = regular(ROOT/'runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe').absolute()
    require(digest(files) == SOURCES and sha256(exe.read_bytes()).hexdigest() == BUN, 'Changed E859 inputs')
    command = """import { familyLists } from './bench/neural/families.ts'
console.log(JSON.stringify(['corp','runner'].flatMap(side => familyLists('dev', side))))"""
    raw = subprocess.check_output([exe, '--no-env-file', '--no-install', '-e', command], cwd=source,
                                  env=dict(os.environ, BUN_RUNTIME_TRANSPILER_CACHE_PATH='0'))
    decks = json.loads(raw)
    require(len(decks) == 48 and all(d['format'] == 'standard' and d['side'] == SIDES[i//24]
                                    for i, d in enumerate(decks)), 'Wrong development lists')
    # First six E859 rotations. Check exactly the 144 combinations that
    # were evaluated, never the rest of a Cartesian product.
    pairs = [(i, 24+(i+r)%24) for r in range(6) for i in range(24)]
    keys = [digest([d['identity'], sorted(d['cards'].items())])[:16] for d in decks]
    records = [(tuple(decks[j]['name'].rsplit('-', 1)[0] for j in pair),
                (tuple(decks[j]['identity'] for j in pair), tuple(keys[j] for j in pair))) for pair in pairs]
    require(len(set(keys)) == 48 and digest(sorted(records)) == GRID, 'Changed development grid')
    return decks, pairs


def schedule(name, pin, rounds):
    if name == 'credit-e991':
        with tarfile.open(regular(ROOT/'cloud-credit-e991/inputs.tar.gz'), mode='r|gz') as archive:
            for item in archive:
                if item.name == '.neural/bounded-ab-source/bench/rust/range.json':
                    require(item.isfile() and 0 < item.size <= 16 << 20, 'Invalid Credit table')
                    raw = archive.extractfile(item).read()
                    break
            else:
                raise ValueError('Missing Credit table')
    else:
        raw = regular(ROOT/(name+'.json')).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed training registrations')
    table = json.loads(raw)
    rows = table['registrations']
    require(len(rows) == 240 and all(len(row) == 432 for row in rows), 'Missing training schedule')
    # The final two positions are recurring lessons. All four learners
    # share the same physical registration pairs, so count each once.
    return table['decks'], [(a, b) for row in rows[:rounds] for a, b in row[:430]]


def distance(left, right):
    """One substitution, addition or deletion of a physical copy costs one."""
    same = sum(min(n, right.get(card, 0)) for card, n in left.items())
    return max(sum(left.values()), sum(right.values())) - same


def proximity(reference, training):
    return [{i: (distance(d['cards'], ref['cards']), d['cards'].keys() == ref['cards'].keys())
             for i, ref in enumerate(reference)
             if d['side'] == ref['side'] and d['identity'] == ref['identity']} for d in training]


def describe(nearest, titles):
    return dict(supported=len(nearest), exact=sum(d == 0 for d in nearest.values()), titles=len(titles),
                within_10=sum(d <= 10 for d in nearest.values()), minimum=min(nearest.values(), default=None),
                median=median(nearest.values()) if nearest else None)


def support(reference, pairs, training, positions, close):
    """Match both identities in one training game before comparing its two lists."""
    target = set(pairs)
    identities = {tuple(reference[j]['identity'] for j in pair) for pair in target}
    observed, near, titles = set(), {}, set()
    matched = 0
    for a, b in positions:
        key = training[a]['identity'], training[b]['identity']
        if key not in identities:
            continue
        observed.add(key)
        matched += 1
        for x, (corp, same_c) in close[a].items():
            for y, (runner, same_r) in close[b].items():
                if (x, y) in target:
                    gap = max(corp, runner)
                    near[x, y] = min(near.get((x, y), gap), gap)
                    if same_c and same_r:
                        titles.add((x, y))
    singles = {}
    for side, name in enumerate(SIDES):
        best, same = {}, set()
        for j in {p[side] for p in positions}:
            for i, (gap, equal) in close[j].items():
                best[i] = min(best.get(i, gap), gap)
                if equal:
                    same.add(i)
        singles[name] = describe(best, same)
    return dict(positions=len(positions), identity_pairs=len(observed), identity_positions=matched,
                cells=describe(near, titles), **singles)


def report():
    decks, pairs = development()
    result = dict(cells=len(pairs), identities=len({(decks[i]['identity'], decks[j]['identity']) for i, j in pairs}),
                  grid=GRID, courses={})
    for name, pin, rounds in (('relay-e859', relay_registration.TABLE, 240),
                              ('stride-e900', stride_registration.TABLE, 240),
                              ('credit-e991', credit_live_registration.TABLE, 120)):
        training, positions = schedule(name, pin, rounds)
        close = proximity(decks, training)
        standard = [(a, b) for a, b in positions if training[a]['format'] == training[b]['format'] == 'standard']
        require(len(standard) == 161*rounds, 'Changed Standard allocation')
        result['courses'][name] = dict(sha256=pin, rounds=rounds,
                                       all=support(decks, pairs, training, positions, close),
                                       standard=support(decks, pairs, training, standard, close))
    return result


if __name__ == '__main__':
    from circuit_panels import place_scorer
    place_scorer(1 << 14)
    data = report()
    print(json.dumps(dict(report=data, sha256=digest(data)), sort_keys=True, allow_nan=False))
