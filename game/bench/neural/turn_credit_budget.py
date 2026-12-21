"""E1218. Spend one or two continuations on a preselected local direction.

Hold the position fixed. Integrate out policy sampling and compare a
paired rollout with averaging two independent ordinary policy draws.
The other-future baselines below are diagnostic and cannot be used at play.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from turn_credit_direction import FIELD, METHODS, N, inputs, load, moments, other, require


def budget(probability, baseline, outcomes, targets):
    """Second moments and alignment. Evaluate each method on three distinct streams."""
    m = moments(probability, baseline, outcomes, targets)
    t = targets.transpose(2, 1, 0)
    p = np.asarray(probability, dtype=float)
    p = p/max(1.,p.sum())
    q = p[1]/p.sum()
    a = p[0]*q
    left, right = -a*t[:,0], a*t[:,1]
    coupled = ((left+right)**2).mean(1)
    separate = (left**2+right**2+2*left*other(right)).mean(1)
    require(np.allclose(coupled, m['energy']-m['sampling']), 'Wrong action integration')
    # Conditional second moment equals paired score squared divided by
    # support, plus a times the squared error in the best scalar baseline.
    best = q*t[:,0]+(1-q)*t[:,1]
    require(np.allclose(coupled/p.sum()+a*((best-baseline)**2).mean(1), m['energy']),
            'Baseline decomposition failed')
    # Other streams at this private deal are deliberately unavailable to
    # a real player. Remove residual baseline estimation noise in expectation
    # with a cross product, without using outcomes or clamping estimates.
    residual = a*(best*(best-other(best))).mean(1)
    oracle = coupled/p.sum()+residual
    held = coupled/p.sum()+a*((best-other(best))**2).mean(1)
    return dict(single=m['energy'], twice=(m['energy']+m['repeat'])/2,
                paired=coupled, separate=separate, held=held, oracle=oracle,
                alignment=m['alignment'])


def compare(aggregate):
    """One row per resample. Normalize by the original one-draw energy."""
    aligned = aggregate['alignment']
    paired = aggregate['paired']
    single = aggregate['single'][:, :1]
    twice = aggregate['twice'][:, :1]
    ordinary = paired[:, :1]
    require(min(single.min(), twice.min(), paired.min()) > 0, 'Undefined scale')
    def delta(x, y):
        return x-y-2*(aligned-aligned[:, :1])
    def scaled(x, y):
        # Diagnostic only. Scale the challenger to match comparator energy.
        return -2*(np.sqrt(y/x)*aligned-aligned[:, :1])
    return {key: 100*v/single for key, v in dict(
        vs_two=delta(paired,twice), vs_pair=delta(paired,ordinary),
        scaled_vs_two=scaled(paired,twice), scaled_vs_pair=scaled(paired,ordinary),
        paired_vs_separate=paired-aggregate['separate'],
        held_vs_single=aggregate['held']-aggregate['single'],
        oracle_vs_single=aggregate['oracle']-aggregate['single'],
        held_vs_two=delta(aggregate['held'],twice),
        oracle_vs_two=delta(aggregate['oracle'],twice),
        alignment=aligned, paired_energy=paired).items()}


def panel(data):
    ids = [i for i, _ in data]
    require(np.array_equal(np.bincount(ids), np.full(N,len(data)//N)), 'Incomplete panel')
    rows = [(i, x) for i, x in data if x is not None]
    sums = {k: np.zeros((N,len(METHODS))) for k in rows[0][1]}
    for i, r in rows:
        for k, v in r.items():
            sums[k][i] += v
    draws = np.random.default_rng(1218).multinomial(N, np.full(N, 1./N), 10000)
    weights = np.vstack([np.ones(N), 1.-np.eye(N), draws])
    scores = compare({k: weights@v for k, v in sums.items()})
    def summary(x):
        return dict(mean=float(x[0]), interval95=np.quantile(x[1+N:],[.025,.975]).tolist(),
                    delete_range=[float(x[1:1+N].min()), float(x[1:1+N].max())])
    return dict(games=len(data), roots=len(rows), effects={
        method: {k: summary(x[:,j]) for k,x in scores.items()} for j,method in enumerate(METHODS)})


def report(directory):
    pins, data = {}, []
    for grid in 'ab':
        trios, pins[grid] = load(directory, grid)
        for trio in trios:
            r = trio[0]
            data.append((grid,r,budget(*inputs(trio)) if r['root'] else None))
    subsets = [('all','ab',FIELD), ('transfer','ab',FIELD[:2]), *((f,'ab',[f]) for f in FIELD),
               ('a','a',FIELD), ('b','b',FIELD)]
    return dict(receipts=pins, units='percentage of ordinary projected actor energy',
                panels={k: panel([(r['index'],x) for g,r,x in data if g in gs and r['corp'] in fs])
                        for k,gs,fs in subsets})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    print(json.dumps(report(cli.parse_args().directory), allow_nan=False, sort_keys=True))
