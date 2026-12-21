"""E1204. Separate changes in simulated world from changes in policy draws."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from math import isclose
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from plans_field import paired
from turn_factor import ORIGINAL, locked, verify
from turn_horizon import FIELD, HORIZONS, forecasts

# Order is (world, play) = 00, 01, 10, 11. Average both complementary
# estimates per design so a lucky draw cannot choose a preferred arm.
PAIRS = dict(world=((0, 2), (1, 3)), play=((0, 1), (2, 3)), both=((0, 3), (1, 2)))


def contrasts(d):
    a, b, c, e = d
    parts = dict(world=((a+b-c-e)/4)**2, play=((a-b+c-e)/4)**2, interaction=((a-b-c+e)/4)**2)
    require(isclose(sum(parts.values()), sum((x-sum(d)/4)**2 for x in d)/4, abs_tol=1e-12),
            'Incomplete contrast')
    return parts


def margins(root, diagonal, crossed):
    if not root:
        return None
    # Reuse the original landmark and terminal scoring for each cell.
    cells = {}
    for swap, paths in enumerate((diagonal, crossed)):
        for p in paths:
            a, w = p['end']['candidate'], p['end']['world']
            key = (w, w ^ swap, a)
            require(w in (0, 1) and a in root['moves'] and key not in cells, 'Unexpected cell')
            cells[key] = p
    require(len(cells) == 8, 'Incomplete crossing')
    result = {h: [] for h in HORIZONS}
    for w in (0, 1):
        for play in (0, 1):
            scores = forecasts(root, {(a, 0): cells[w, play, a] for a in root['moves']}, 1)
            if scores is None:
                return None
            for h, (a, b) in scores.items():
                result[h].append(b-a)
    return result


def choose(root, d):
    a, b = root['moves'] if root else (-1, -1)
    choices = dict(sampled=a, greedy=root['greedy'] if root else a, four=b if d and sum(d) > 0 else a)
    for design, pairs in PAIRS.items():
        for k, (i, j) in enumerate(pairs):
            choices[design+str(k)] = b if d and d[i]+d[j] > 0 else a
    return choices


def study(data, horizon):
    sums, counts = Counter(), {k: Counter() for k in PAIRS}
    games, complete = [], 0
    for ref, values in data:
        d = values[horizon] if values else None
        if d:
            complete += 1
            sums.update(contrasts(d))
            for key, pairs in PAIRS.items():
                for i, j in pairs:
                    product = d[i]*d[j]
                    counts[key]['split' if product < 0 else 'tie' if product == 0 else 'same'] += 1
        choices = choose(ref['root'], d)
        if d:
            require(choices['both0'] == ref['choices'][horizon], 'Changed original choice')
        # Real winners are joined only after ranking. Keep the original
        # cap as no Runner win and the no-root games in every denominator.
        games.append(dict(index=ref['index'], **{k: ref['actual'][str(a)] for k, a in choices.items()}))
    # Two policy estimates for each design are paired within every game.
    # Cluster over the physical opening across both policies and rivals.
    rows = [dict(g, **{k: g[k+str(i)] for k in PAIRS}) for g in games for i in (0, 1)]
    comparisons = {}
    for name, other in (('four', 'sampled'), ('four', 'greedy'), ('four', 'both0'),
                        ('four', 'both'), ('world', 'play'), ('world', 'both'), ('play', 'both')):
        comparisons[name+'-'+other] = paired(rows if name in PAIRS or other in PAIRS else games, name, other)
    total = sum(sums.values())
    return dict(games=len(games), complete=complete, votes=counts,
                variation={k: v/total if total else None for k, v in sums.items()},
                square_change={k: 4*(sums[k]+sums['interaction'])/complete if complete else None
                               for k in ('world', 'play')},
                wins={k: sum(r[k]['winner'] == 'runner' for r in rows)/2
                      for k in ('sampled', 'greedy', 'both0', *PAIRS, 'four')}, comparisons=comparisons)


def read(folder, grid):
    references, ev = locked(folder.parent, grid)
    raw = (folder/'result.json').read_bytes()
    header = json.loads(raw)
    proof = header['evidence']
    require(proof == dict(original=ORIGINAL, seed=ev['seed'], pins=ev['pins'], code=proof['code']),
            'Unexpected run')
    files, rows = {}, []
    for offset in range(0, 144, 16):
        name = f'{offset}.json'
        body = (folder/name).read_bytes()
        files[name] = sha256(body).hexdigest()
        rows.extend(json.loads(body))
    require(files == header['files'], 'Changed factor data')
    verify(rows, references)
    return ([(ref, margins(ref['root'], ref['paths'], row['paths']))
             for ref, row in zip(references, rows, strict=True)], proof['code'], sha256(raw).hexdigest())


def report(left, right):
    a, code, x = read(left, 'a')
    b, other, y = read(right, 'b')
    require(code == other, 'Different workers')
    fields = [('all', FIELD), ('transfer', FIELD[:2]), *((k, (k,)) for k in FIELD)]
    return dict(a=x, b=y, code=code, panels={
        name: {h: study([(r, d) for r, d in a+b if r['corp'] in foes], h) for h in HORIZONS}
        for name, foes in fields})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('left', type=Path)
    cli.add_argument('right', type=Path)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
