"""E1376. Report the original shuffles, fresh development shuffles and their mean.

Run fork_replication.py [--through parent|ordinary|all] in the E1375 CPU
environment after the corresponding stages have verified. No live games.
"""
import argparse
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import digest, require
import fork_redraw as redraw
import fork_strength as s


def join(stages):
    """Attach the common starting policies before undoing the treatment crossover."""
    require(tuple(stages) in (redraw.LABELS[:1], redraw.LABELS[:2], redraw.LABELS),
            'Expected parent, ordinary or all arms')
    starts = {job: {(lane, 0): stages['parent'][job][lane, 0] for lane in s.LANES} for job in s.JOBS}

    def include(key):
        source = stages[key]
        result = {}
        for job in s.JOBS:
            entries = dict(starts[job])
            for lane in s.LANES:
                if (lane, 0) in source[job]:
                    require(entries[lane, 0] == source[job][lane, 0], 'Different starting panels')
                entries[lane, s.ROUNDS] = source[job][lane, s.ROUNDS]
            result[job] = entries
        return result

    if 'ordinary' not in stages:
        return s.combine(starts, [], 0)
    return s.combine(include('ordinary'), [include(k) for k in tuple(stages)[2:]], s.ROUNDS)


def folds(first, second, crossed, age):
    """Pool within registration. The shift measures repeat minus original, in points."""
    require(first.keys() == second.keys() and {'parent', 'hard_control'} <= first.keys(),
            'Different methods across shuffles')
    values = {}
    totals = {}
    for name in first:
        pair = np.stack((first[name], second[name]))
        require(pair.ndim == 4 and pair.shape[:3] == (2, 4, 144)
                and pair.shape[-1] in (1, 3) and np.isin(pair, [0, 1]).all(), 'Incomplete paired field')
        counted = pair
        if name == 'hard_control':
            require(np.array_equal(pair[:, ::2], pair[:, 1::2]), 'Mismatched same-seat control')
            counted = pair[:, ::2]
        totals[name] = dict(wins=int(counted.sum()), n=counted.size)
        values[name] = pair.mean(-1)
    scores = {}
    for label, op in [('original', lambda v: v[0]), ('redraw', lambda v: v[1]),
                      ('pooled', lambda v: v.mean(0)), ('shift', lambda v: v[1]-v[0])]:
        scores[label] = s.contrast({k: op(v) for k, v in values.items()}, crossed, age, {})['changes_pp']
    return dict(pooled_totals=totals, **scores)


def compare(a, b):
    require(a.keys() == b.keys(), 'Different arms')
    for arm in a:
        for job in s.JOBS:
            for lane in s.LANES:
                require(a[arm][job][lane, 0]['sha'] == b[arm][job][lane, 0]['sha'],
                        'Different checkpoints on redraw')
    keys, first = s.aligned(a)
    other, second = s.aligned(b)
    require(keys == other, 'Different physical lists on redraw')
    _, crossed = s.cache_strength.resample(keys, draws=8000)
    result = {}
    age = s.ROUNDS if 'ordinary' in a else 0
    for seat in s.SIDES:
        result[seat] = {}
        for field, rivals in s.METRICS.items():
            indices = [s.FINAL.index(r) for r in rivals]
            x, y = [{k: t[seat][..., indices] for k, t in v.items()} for v in (first, second)]
            result[seat][field] = folds(x, y, crossed, age)
    return result


def report(through):
    labels = {'parent': redraw.LABELS[:1], 'ordinary': redraw.LABELS[:2], 'all': redraw.LABELS}[through]
    old, fresh, evidence = {}, {}, {}
    controls = None
    for label in labels:
        header, fresh[label], old[label] = redraw.evaluate(label, include_original=True)
        require(controls is None or controls == header['controls'], 'Changed redraw controls')
        controls = header['controls']
        evidence[label] = dict(primary=header['primary'], redraw=digest(redraw.ROOT/(label+'.json')))
    groups = join(fresh)
    expense = {}
    for name, grid in groups.items():
        records = [r for lane in grid.values() for r in lane.values()]
        expense[name] = dict(seconds=sum(r['seconds'] for r in records),
                             caps=sum(len(g.capped) for r in records for g in r['games']))
    return dict(inputs=evidence, redraw_panels=expense, scores=compare(join(old), groups))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--through', choices=('parent', 'ordinary', 'all'), default='parent')
    args = cli.parse_args()
    if os.environ.get('CUDA_VISIBLE_DEVICES') != '-1':
        cli.error('Use the CPU evaluator')
    print(json.dumps(report(args.through), sort_keys=True, allow_nan=False))
