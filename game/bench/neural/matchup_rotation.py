"""E659. Keep the exact decks in every E657 batch and change only the pairing.

From game/ use matchup_rotation.py E657 NEW --stage, then --run and
--evaluate with CUDA hidden for evaluation. Use --panels for readback.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import span_parents

PINS = {'a': '3e61bb5e1c2a83597b46632d879d3375cd92da9afd0155d26217a29397e7d9ff',
        'b': '660b1b0763b0d697184f35264cd97a3727913b3d1265534550b9af6a6e4601e5'}
POOLS = (('standard', 0, 161), ('open', 161, 430))


def deck(registration):
    return registration['identity'], tuple(sorted(registration['cards'].items()))


def rebalance(pairs, seen):
    """Keep all lists, allocating extra Runner slots by remaining opponents."""
    corp = [deck(c) for c, _ in pairs]
    available = {deck(r): r for _, r in pairs}
    ranked = sorted(available, key=lambda r: sum((c, r) in seen for c in corp))
    extra = len(corp) - len(ranked)
    require(0 <= extra <= len(ranked), 'Cannot allocate distinct extra Runner slots')
    extras = iter(ranked[:extra])
    used, result = set(), []
    for c, r in pairs:
        runner = deck(r)
        result.append([c, available[next(extras)] if runner in used else r])
        used.add(runner)
    return result


def match(pairs, seen, anchor):
    """Match Corp to Runner *slots*, retaining repeated copies of a list."""
    corp, runner = zip(*[(deck(c), deck(r)) for c, r in pairs], strict=True)
    n = len(corp)
    require(anchor in (0, 1) and len(set(corp)) == n, 'Expected distinct Corp lists')
    # Start near the opposite end of the rotation. Augment if an earlier
    # match would prevent some later registration finding a fresh opponent.
    owner = [None]*n

    def augment(i, visited):
        for offset in range(n):
            j = (i+n//2+offset) % n
            if j in visited or (corp[i], runner[j]) in seen:
                continue
            visited.add(j)
            if owner[j] is None or augment(owner[j], visited):
                owner[j] = i
                return True
        return False

    require(all(augment(i, set()) for i in range(n)), 'No complete unseen matching')
    order = sorted(enumerate(owner), key=lambda ji: ji[1-anchor])
    out = [[pairs[i][0], pairs[j][1]] for j, i in order]
    keys = {(deck(c), deck(r)) for c, r in out}
    require(len(keys) == n and not keys & seen and
            all(x[anchor] == y[anchor] for x, y in zip(out, pairs, strict=True)) and
            Counter(deck(x[1-anchor]) for x in out) == Counter(deck(x[1-anchor]) for x in pairs),
            'Repeated opponent or changed deck frequency')
    seen.update(keys)
    return out


def earlier(arm):
    pin = span_parents.PARENTS['span-'+arm]
    path = span_parents._attempt()/(pin['job']+'.tar.gz')
    target = f".neural/{pin['job']}/lane{pin['lane']}-workload.json"
    with tarfile.open(path, mode='r|gz') as archive:
        for item in archive:
            if item.name == target:
                require(item.isfile() and 0 < item.size < 128 << 20, 'Unexpected workload')
                data = archive.extractfile(item).read()
                require(sha256(data).hexdigest() == pin['workload'], 'Changed E475 workload')
                return json.loads(data)['rounds']
    raise ValueError('Missing E475 workload')


def rotate(source, arm):
    old = earlier(arm)
    prior = {(deck(c), deck(r)) for row in old for c, r in row['pairs']}
    seen = set(prior)
    workload = json.loads((source/(arm+'.json')).read_bytes())
    rows = workload['rounds']
    require(len(rows) == 12 and len(old) == 40, 'Wrong schedule length')
    for i, row in enumerate(rows):
        pairs = row['pairs']
        require(len(pairs) == row['games'] == 432 and pairs == old[i]['pairs']
                and row['seed'] == f'fresh-657-{arm}/{i}/0', 'Changed parent or E657 order')
        for format_name, start, end in POOLS:
            block = pairs[start:end]
            require(all(c['format'] == r['format'] == format_name for c, r in block), 'Wrong format')
            pairs[start:end] = match(block, seen, 'ab'.index(arm))
        require(pairs[-2:] == old[i]['pairs'][-2:], 'Changed lesson')
    require(len(seen-prior) == 12*430, 'Unexpected recurring matchup')
    return json.dumps(workload, ensure_ascii=False, separators=(',', ':')).encode()


def stage(source, root):
    import encoder_stretch as study
    study.check_workloads(source)
    raw = {arm: rotate(source, arm) for arm in 'ab'}
    require({arm: sha256(data).hexdigest() for arm, data in raw.items()} == PINS, 'Wrong rotation')
    root.mkdir()
    for arm, data in raw.items():
        (root/(arm+'.json')).write_bytes(data)
    study.check_workloads(root, pins=PINS)


def report(source, root, *, panels=False):
    import encoder_stretch as study
    study.check_workloads(source)
    study.check_workloads(root, pins=PINS)
    ordinary, old = study.session(source, 'dense')
    changed, new = study.session(root, 'rotate', pins=PINS)
    require(ordinary['timeline']['unix_end'] < changed['timeline']['unix_start'], 'Overlapping sessions')

    def compare(base, target, arm):
        def recipe(options):
            return {k: v for k, v in options.items() if k not in ('workload', 'workload_sha256')}
        require(recipe(old[arm][2]) == recipe(new[arm][2]), 'Different learner recipe')
        return dict(dense=old[arm][0], rotate=new[arm][0])

    paired = study.grid.report(source/'dense', root/'rotate', panels, candidate='rotate',
                               reference=source/'graph', comparison=compare, suite='stretch-e657')
    return dict(ordinary=ordinary, rotated=changed, paired=paired)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('root', type=Path)
    mode = parser.add_mutually_exclusive_group()
    for option in ('stage', 'run', 'evaluate', 'panels'):
        mode.add_argument('--'+option, action='store_true')
    args = parser.parse_args()
    source, root = args.source, args.root
    if args.stage:
        stage(source, root)
        print(json.dumps(PINS))
    else:
        import encoder_stretch as study
        if args.run:
            study.check_workloads(source)
            study.session(source, 'dense')
            study.launch(root, root/'rotate', tail_release=True, fresh='rotate')
        if args.evaluate:
            study.report(source, panels=True)
            report(source, root)
            study.grid.evaluate(source/'dense', root/'rotate', reference=source/'graph',
                                candidate='rotate', suite='stretch-e657', rounds=study.ROUNDS)
        print(json.dumps(report(source, root, panels=args.panels or args.evaluate), allow_nan=False))
