"""E1453. Screen four contingent plans after one round, then spend on two.

From operator game/ run plan_screen.py with the E1223 CPU environment.
Use only previously sampled worlds to score plans. A plan is an initial
move plus a fixed stream of Runner policy draws for the next two turns.
Each actual response remains conditional on that seat's observation.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import turn_coordination as source


NAMES = ('sample', 'broad', 'deep', 'screen', 'follow', 'full')
# (world, Corp stream) equals 00,01,10,11 for indices 0..3.
# Each diagonal varies both. Each third scenario gets equal probability.
ORDERS = (((0, 3), 1), ((0, 3), 2), ((1, 2), 0), ((1, 2), 3))
DIFFS = (('screen', 'deep'), ('screen', 'broad'), ('screen', 'follow'),
         ('screen', 'full'), ('screen', 'sample'), ('deep', 'sample'), ('follow', 'sample'))


def select(first, late, pair, extra):
    """Screen on two worlds. Only survivors receive their later forecasts."""
    require((pair, extra) in ORDERS, 'Invalid scenario order')
    opening = first[:, pair].sum(axis=1)
    top = sorted(sorted(range(4), key=lambda i: -opening[i])[:2])
    score = late[np.ix_(top, (*pair, extra))].sum(axis=1)
    return top[int(score.argmax())], top


def allocate(values, costs):
    """Average over the four possible assignments before looking at wins."""
    probs = np.zeros((len(NAMES), 4))
    probs[0, :2] = .5
    steps = np.zeros(len(NAMES))
    if values is None:
        probs[:] = probs[0]
        return probs, steps
    require(values.shape == costs.shape == (2, 4, 4) and (np.abs(values) <= 1).all()
            and np.isfinite(costs).all() and (costs[0] > 0).all()
            and (costs[0] <= costs[1]).all(), 'Broken plan table')
    early, late = values
    short, long = costs
    probs[1, early.sum(axis=1).argmax()] = 1
    probs[4, late[:2].sum(axis=1).argmax()] = 1
    probs[5, late.sum(axis=1).argmax()] = 1
    steps[1], steps[4], steps[5] = short.sum(), long[:2].sum(), long.sum()
    for pair, extra in ORDERS:
        deep = late[:, pair].sum(axis=1).argmax()
        screened, top = select(early, late, pair, extra)
        probs[2, deep] += .25
        probs[3, screened] += .25
        steps[2] += long[:, pair].sum()/4
        # Two one-round losers, two three-scenario two-round survivors.
        eliminated = [i for i in range(4) if i not in top]
        steps[3] += (short[np.ix_(eliminated, pair)].sum()
                     + long[np.ix_(top, (*pair, extra))].sum())/4
    require((probs.sum(axis=1) == 1).all(), 'Unbalanced plan mixture')
    return probs, steps


def tables(simulations):
    root = simulations[0]['root']
    original = source.pool.choices(*simulations)
    paths = [row['paths'] for row in simulations]
    if original is None:
        if root:
            require(sum(map(len, paths)) == 16 and all(
                p['end']['kind'] == 'invalid' and p['end']['steps'] == 0
                for group in paths for p in group), 'Unexpected forecast failure')
        else:
            require(not any(paths), 'Unexpected simulation without a fork')
        return None, None

    values = np.full((2, 4, 4), np.nan)
    steps = np.zeros_like(values)
    for (rx, cx), group in zip(source.pool.trial.FLIPS, paths, strict=True):
        for p in group:
            end = p['end']
            w = end['world']
            i = 2*root['moves'].index(end['candidate']) + (w ^ rx)
            j = 2*w + (w ^ cx)
            require(w in (0, 1) and steps[0, i, j] == 0, 'Repeated scenario')
            for h, name in enumerate(('one', 'two')):
                if name in p:
                    values[h, i, j] = p[name]['value']
                    steps[h, i, j] = p[name]['steps']
                else:
                    require(end['kind'] == 'terminal' and end['winner'] in ('runner', 'corp'),
                            'Unfinished forecast')
                    values[h, i, j] = 1 if end['winner'] == 'runner' else -1
                    steps[h, i, j] = end['steps']
            require(steps[1, i, j] == end['steps'], 'Wrong horizon')
    require(np.allclose(values.mean(-1).reshape(2, 2, 2), original, atol=1e-12, rtol=0),
            'Changed plan ordering or forecasts')
    return values, steps


def collect(folder):
    previous = source.report(folder)
    require(sha256(json.dumps(previous, sort_keys=True, allow_nan=False).encode()).hexdigest()
            == '8efa6c9da5cd914e85bf8dc26a960092e96eaea95b30e60dd028f21c88afc289',
            'Different input corpus')
    shape = (2, 2, 3, 144)
    wins, cost, caps = [np.full((*shape, len(NAMES)), np.nan) for _ in range(3)]
    usable = np.zeros(shape, dtype=bool)
    reference = np.zeros((*shape, len(source.pool.NAMES)))
    for k, which in enumerate(source.pool.PINS):
        for j, grid in enumerate('ab'):
            for a, b, r, c, low, high in source.archived(folder, grid, which):
                index = (k, j, source.FOES.index(a['corp']), a['index'])
                require(np.isnan(wins[index]).all(), 'Duplicate assignment')
                values, steps = tables((a, b, r, c))
                probs, cost[index] = allocate(values, steps)
                usable[index] = values is not None
                moves = a['root']['moves'] if a['root'] else [-1, -1]
                events = [row['actual'][str(m)] for m in moves for row in (low, high)]
                outcome = np.array([float(e['winner'] == 'runner') for e in events])
                wins[index] = probs @ outcome
                caps[index] = probs @ np.array([e['winner'] is None for e in events])
                reference[index] = source.pool.outcomes(source.pool.choices(a, b, r, c), outcome.reshape(2, 2))
    require(np.isfinite(wins).all() and usable.sum() == 1643 and np.array_equal(
        wins[..., [0, 1, 4, 5]], reference[..., [3, 4, 5, 0]]), 'Different fixed-policy games')
    return wins, cost, caps, usable


def panel(data, keys, draws, rivals):
    wins, cost, caps, usable = (np.take(x, rivals, axis=2) for x in data)
    diffs, detail = {}, {}
    for left, right in DIFFS:
        name = left+'_vs_'+right
        i, j = NAMES.index(left), NAMES.index(right)
        d = wins[..., i]-wins[..., j]
        alt = d + caps[..., i]-caps[..., j]
        diffs[name] = d.mean(axis=(0, 1, 2))
        detail[name] = dict(by_shuffle_pp=(100*d.mean((1, 2, 3))).tolist(),
                            by_grid_pp=(100*d.mean((0, 2, 3))).tolist(),
                            cap_range_pp=[float(100*min(d.mean(), alt.mean())),
                                          float(100*max(d.mean(), alt.mean()))])
    estimates = source.pool._summaries(keys, draws, diffs)
    for name, item in estimates.items():
        del item['leave_one_family_pp']
        item.update(detail[name])
    return dict(games=usable.size, usable=int(usable.sum()),
                wins=dict(zip(NAMES, wins.sum((0, 1, 2, 3)).tolist(), strict=True)),
                steps=dict(zip(NAMES, cost.sum((0, 1, 2, 3)).tolist(), strict=True)),
                effects=estimates)


def report(folder):
    data = collect(folder)
    keys = source.pool.families()
    draws = source.pool.resample(keys, draws=10000)
    return {name: panel(data, keys, draws, rivals) for name, rivals in source.SCOPES.items()}


if __name__ == '__main__':
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU only')
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
