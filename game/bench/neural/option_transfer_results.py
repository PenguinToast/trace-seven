"""Paired development outcomes on every registration. Each deal keeps all five policies."""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from option_flow import PHASES, COMPARISONS
import option_transfer as run
from option_transfer import ARMS, FIELD, WIDTH, SHARDS
from response_grid import resample, _summaries, support


CONTRASTS = (('grouped', 'plain'), ('grouped', 'hold'), ('grouped', 'parent'),
             ('grouped', 'collapsed'), ('collapsed', 'plain'), ('plain', 'parent'))


def read(root, pins, *, spec, directory, seed):
    require(isinstance(pins, list) and len(pins) == len(set(pins)) == SHARDS
            and all(re.fullmatch('[0-9a-f]{64}', v) for v in pins), 'Missing or repeated shard')
    rows, totals, seen = [], Counter(), set()
    for shard, digest in enumerate(pins):
        path = directory(root, shard)
        report = json.loads(run.field.pilot.checked(path/'complete.json', digest))
        require(report['spec'] == spec and report['shard'] == shard and report['seconds'] > 0
                and set(report['files']) == {f'{i}.json' for i in run.offsets(shard)}, 'Changed run')
        for i in run.offsets(shard):
            name = f'{i}.json'
            block = json.loads(run.field.pilot.checked(path/name, report['files'][name]))
            n = run.validate(block['rows'], run.jobs(i, seed))
            counts = block['counts']
            require(i not in seen and set(counts) == {'runner', 'evaluated'}
                    and n == counts['runner'] and 0 < counts['evaluated'] <= n, 'Incomplete observations')
            seen.add(i)
            totals.update(counts)
            rows.extend(block['rows'])
    require(len(seen)*WIDTH == 144, 'Incomplete development deals')
    return rows, dict(totals)


def outcomes(rows):
    wins = np.full((144, len(FIELD), len(ARMS)), -1, dtype=int)
    for row in rows:
        i = row['index']
        require(type(i) is int and 0 <= i < len(wins) and row['winner'] in ('corp', 'runner'), 'Invalid result')
        key = (i, FIELD.index(row['corp']), ARMS.index(row['arm']))
        require(wins[key] == -1, 'Repeated outcome')
        wins[key] = int(row['winner'] == 'runner')
    require((wins >= 0).all(), 'Incomplete grid')
    return wins


def mechanisms(rows):
    require(len(rows) and all(r['arm'] == 'grouped' and set(r['flow']) == set(PHASES) for r in rows),
            'Unexpected diagnostic population')
    result = {}
    for phase in PHASES:
        total = Counter()
        for r in rows:
            values = r['flow'][phase]
            n = values['count']
            require(type(n) is int and n >= 0, 'Invalid count')
            for c in COMPARISONS:
                tv, kl = values[c+'_tv'], values[c+'_kl']
                require(0 <= tv <= n+1e-6 and 0 <= kl < np.inf and (n or tv == kl == 0),
                        'Invalid divergence')
            require(phase != 'opening' or values['erased_kl'] == values['erased_tv'] == 0,
                    'Code persistence changed an opening')
            total.update(values)
        require(total['count'] > 0, 'No eligible mains')
        result[phase] = dict(count=total['count'], **{
            c: dict(tv_pct=100*total[c+'_tv']/total['count'], nats_per_game=total[c+'_kl']/len(rows))
            for c in COMPARISONS})
    return result


def compare(keys, grids):
    """Pair by physical cell across seeds, opponents and fits."""
    require(support.digest(sorted(keys)) == support.GRID and grids, 'Changed deck families')
    wins = np.stack([outcomes(rows) for rows in grids], axis=1)
    weights = resample(keys, draws=10000)
    result = {}
    for name, group in [('transfer', FIELD[:2]), *((f, (f,)) for f in FIELD)]:
        panel = wins[:, :, [FIELD.index(f) for f in group], :]
        pairs = {a+'-'+b: panel[..., ARMS.index(a)]-panel[..., ARMS.index(b)] for a, b in CONTRASTS}
        effects = _summaries(keys, weights, {k: v.mean((1, 2)) for k, v in pairs.items()})
        for k, delta in pairs.items():
            effects[k].update(added=int((delta == 1).sum()), lost=int((delta == -1).sum()),
                              net_by_grid=delta.sum((0, 2)).tolist())
        selected = [r for rows in grids for r in rows if r['corp'] in group and r['arm'] == 'grouped']
        result[name] = dict(games=len(selected), effects=effects, flow=mechanisms(selected),
                            wins=dict(zip(ARMS, panel.sum((0, 1, 2)).tolist(), strict=True)))
    return result


def report(pins):
    root = run.field.cpu()
    run.frozen(root)
    rows, counts = read(root, pins, spec=run.manifest(), directory=run.directory, seed=run.SEED)
    return dict(pins=pins, counts=counts, total_steps=sum(r['steps'] for r in rows),
                panels=compare(run.turn_robust.families(), [rows]))



def parent_replays(a, b):
    """The unmodified Runner receives the same seed on both fits in a grid."""
    def index(rows):
        controls = [r for r in rows if r['arm'] == 'parent']
        result = {(r['index'], r['corp']): r for r in controls}
        require(len(controls) == len(result) == 144*len(FIELD), 'Missing or repeated parent')
        return result

    x, y = index(a), index(b)
    require(x.keys() == y.keys(), 'Different reference deals')
    for k in x:
        if x[k]['trace'] == y[k]['trace']:
            require((x[k]['winner'], x[k]['steps']) == (y[k]['winner'], y[k]['steps']),
                    'Identical parent play changed outcome')
    return {field: [list(k) for k in sorted(x) if x[k][field] != y[k][field]]
            for field in ('trace', 'steps', 'winner')}


def replication(pins, training):
    import option_repeat as repeat
    out = repeat.report(pins, training)
    root = run.field.cpu()
    checks, steps = {}, {}
    for grid in repeat.SEEDS:
        parents = []
        for fit in ('original', 'repeat'):
            manifest, _, where = repeat.assignment(fit, grid, training if fit == 'repeat' else None)
            key = fit+'-'+grid
            rows, _ = read(root, pins[key], spec=manifest(), directory=where, seed=repeat.SEEDS[grid])
            parents.append(rows)
            steps[key] = sum(r['steps'] for r in rows)
        checks[grid] = parent_replays(*parents)
    return dict(out, controls=checks, steps=steps)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('pins', type=json.loads)
    cli.add_argument('--training', type=json.loads, help='Also check both fits on both grids')
    args = cli.parse_args()
    out = report(args.pins) if args.training is None else replication(args.pins, args.training)
    print(json.dumps(out, sort_keys=True, allow_nan=False))
