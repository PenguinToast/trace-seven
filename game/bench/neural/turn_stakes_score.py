"""E1249. Score the public-score intervention only after all four cells close.

Pass the output parent followed by terminal result hashes in order
A early, A close, B early, B close. No confirmation or policy changes.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from turn_repeat_score import signal
from turn_stakes import ARMS_BY_TIME, BATCH, FIELD, REFEREE, REPORT, RUNNERS, validate


def read(folder, grid, arm, pin):
    root = folder/f'turn-stakes-e1249-{grid}-{arm}'

    def load(name, expected):
        data = regular(root/name).read_bytes()
        require(sha256(data).hexdigest() == expected, 'Changed game evidence')
        return json.loads(data)

    result = load('result.json', pin)
    proof, files = result['evidence'], result['files']
    require(proof['grid'] == grid and proof['arm'] == arm and proof['pilot'] is False
            and proof['reference'] == REFEREE and proof['pins']['runner'] == RUNNERS[grid]
            and proof['pins']['report'] == REPORT, 'Wrong engine, parent or arm')
    offsets = list(range(0,144,BATCH))
    require(set(files) == {f'{i}.json' for i in offsets}, 'Wrong batch inventory')
    rows = {}
    for offset in offsets:
        name = f'{offset}.json'
        chunk = load(name, files[name])
        validate(chunk, grid, arm, offset)
        for i, row in enumerate(chunk['rows']):
            key = row['index'], row['corp']
            require(key not in rows, 'Duplicate opening')
            rows[key] = effects(row, [r[i]['actual'] for r in chunk['repeats']])
    return rows, {k:proof[k] for k in ('runtime','code','torch','reference')}


def effects(row, futures):
    root = row['root']
    a, b = map(str, root['moves']) if root else ('-1','-1')
    records = [row['actual'], *futures]
    require(len(records) == 3 and all(set(r) == {a,b} for r in records), 'Incomplete repeats')
    contrasts = [int(r[b]['winner'] == 'runner')-int(r[a]['winner'] == 'runner') for r in records]
    delta = sum(contrasts)
    result = dict(roots=int(bool(root)), ranked=int(row['scores'] is not None),
                  splits=sum(abs(d) for d in contrasts), signal=signal(contrasts),
                  caps=sum(e['kind'] != 'terminal' for x in records for e in x.values()),
                  baseline=sum(r[a]['winner'] == 'runner' for r in records))
    for h in ('greedy','next','one','two'):
        require(str(row['choices'][h]) in (a,b), 'Wrong recommendation')
        result[h] = delta*int(str(row['choices'][h]) == b)
    result['depth'] = result['two']-result['next']
    return result


def compare(early, close, draws):
    # Each row is one registration, with all sibling deals and rivals.
    require(len(early) == len(close) == draws.shape[1]
            and len({len(r) for r in [*early,*close]}) == 1, 'Unpaired groups')
    width = len(early[0])
    n = len(early)*width
    result = dict(games=n, pairs=3*n, difference={})

    def interval(x):
        return [float(x.mean()), *np.quantile((draws @ x)/len(x), [.025,.975]).tolist()]

    arrays = {}
    for arm,rows in zip(ARMS_BY_TIME,(early,close)):
        totals = {k:np.array([sum(r[k] for r in group) for group in rows]) for k in rows[0][0]}
        report = result[arm] = {k:int(v.sum()) for k,v in totals.items() if k != 'signal'}
        for k in ('signal','greedy','next','one','two','depth'):
            x = totals[k]/width
            if k != 'signal':
                x *= 100/3
            arrays[arm,k] = x
            report[k+'_interval'] = interval(x)
    for k in ('signal','depth','two'):
        result['difference'][k] = interval(arrays['close',k]-arrays['early',k])
    return result


def report(folder, pins):
    tables, code = {}, None
    for (grid,arm),pin in zip([(g,a) for g in 'ab' for a in ARMS_BY_TIME], pins, strict=True):
        table, source = read(folder, grid, arm, pin)
        require(code is None or code == source, 'Different runtime or comparison')
        code = source
        tables[grid,arm] = table

    draws = np.random.default_rng(1249).multinomial(144, np.full(144,1/144), 10000)
    data = {}
    for label,rivals in [('all',FIELD),('transfer',FIELD[:2]),*((f,(f,)) for f in FIELD)]:
        cells = [[[tables[g,t][i,f] for g in 'ab' for f in rivals] for i in range(144)]
                 for t in ARMS_BY_TIME]
        data[label] = compare(*cells, draws)
    return dict(pins=pins, panels=data)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('pins', nargs=4)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
