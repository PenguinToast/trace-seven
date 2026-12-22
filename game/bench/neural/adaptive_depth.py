"""Allocate four paired rounds after observing two one-round forecasts.

Columns are physical registrations. Each row fixes the learner, opponent
and assignment of draws. Use the same resampled columns throughout.
Margins and win differences are alternative minus reference throughout.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require


def pin(report, expected):
    actual = sha256(json.dumps(report, sort_keys=True, allow_nan=False).encode()).hexdigest()
    require(actual == expected, f'Unexpected source study {actual}')


def choose(first, second, broad, deep):
    """Only the first two one-round forecasts can determine the allocation."""
    require(all(x.shape == first.shape and np.isfinite(x).all() for x in (first, second, broad, deep)),
            'Incomplete forecast matrix')
    agree = ((first > 0) & (second > 0)) | ((first < 0) & (second < 0))
    return dict(two=first+second > 0, broad=broad > 0, deep=deep > 0,
                adaptive=np.where(agree, deep, broad) > 0,
                stop=np.where(agree, first+second, broad) > 0), agree


def counts(draws, agree, active):
    """Match depth frequency per stratum, restricting randomization to actual forks."""
    n = draws @ active.T
    return np.divide(draws @ agree.T, n, out=np.zeros(n.shape), where=n > 0)


def contrast(draws, adaptive, breadth, depth, frequency):
    """Difference vs a random assignment at the same depth count, in each resample."""
    total = draws @ (adaptive-breadth).T
    total -= frequency * (draws @ (depth-breadth).T)
    return total.mean(axis=1)/draws.sum(axis=1)


def interval(values):
    return dict(mean=float(values[0]), interval95=np.quantile(values[1:], [.025, .975]).tolist())


def compare(first, second, broad, deep, outcome, active, costs=None, *, seed):
    """Measure changes per scheduled game. A missing fork must contribute zero."""
    require(active.ndim == 2 and active.shape[1] == 144 and active.dtype == bool
            and active.any() and np.max(np.abs(outcome)) <= 1
            and all(x.shape == active.shape and not x[~active].any()
                    for x in (first, second, broad, deep, outcome)), 'Invalid schedule')
    choices, agree = choose(first, second, broad, deep)
    draws = np.random.default_rng(seed).multinomial(144, np.full(144, 1/144), size=10000)
    draws = np.vstack((np.ones(144), draws))
    freq = counts(draws, agree, active)

    def estimate(x):
        return interval((draws @ x.mean(axis=0))/144)

    def effects(values):
        result = {k: estimate(v) for k, v in values.items()}
        for base in ('broad', 'two', 'deep', 'stop'):
            result['adaptive_vs_'+base] = estimate(values['adaptive']-values[base])
        result['stop_vs_broad'] = estimate(values['stop']-values['broad'])
        result['stop_vs_random'] = interval(contrast(
            draws, values['stop'], values['broad'], values['two'], freq))
        result['stop_vs_two'] = estimate(values['stop']-values['two'])
        result['adaptive_vs_random'] = interval(contrast(
            draws, values['adaptive'], values['broad'], values['deep'], freq))
        return result

    result = dict(active=int(active.sum()), assignments=active.size, extend=int(agree.sum()),
                  win_pp=effects({k: 100.*v*outcome for k, v in choices.items()}),
                  switch={k: float(v.mean()) for k, v in choices.items()},
                  vs_broad={k: float((v ^ choices['broad']).mean()) for k, v in choices.items()})
    if costs is not None:
        two, four, longer = costs
        require(all(c.shape == active.shape and not c[~active].any()
                    and np.isfinite(c).all() for c in costs) and (two[active] > 0).all()
                and (four >= two).all() and (longer >= two).all(), 'Invalid simulator costs')
        result['steps'] = effects(dict(two=two, broad=four, deep=longer,
                                       adaptive=np.where(agree, longer, four),
                                       stop=np.where(agree, two, four)))
    return result


def simulated_cost(ref, crossed):
    """Action steps from the root inclusive. The deeper continuation reuses its prefix."""
    cells = np.zeros((2, 4))
    seen = set()
    for swap, paths in enumerate((ref['paths'], crossed)):
        for p in paths:
            end = p['end']
            w, move = end['world'], end['candidate']
            key = swap, w, move
            require(w in (0, 1) and key not in seen and move in ref['root']['moves']
                    and end['kind'] in ('terminal', 'horizon'), 'Invalid simulated path')
            seen.add(key)
            one = p.get('one', end)['steps']
            two = p.get('two', end)['steps']
            require(0 < one <= two == end['steps'] and
                    ('two' in p or end['kind'] == 'terminal'), 'Wrong cutoff')
            cells[:, 2*w+(w ^ swap)] += one, two
    require(len(seen) == (8 if ref['root'] else 0), 'Missing decision branches')
    return cells


def read_grid(folder, grid):
    """Use the E1208 join. Read the same pinned crossings again for step counts."""
    import turn_precision as prior
    real, _, _ = prior.panel(folder, grid, 3)
    directory = folder/f'turn-factor-e1204-{grid}'
    forecasts, _, digest = prior.read(directory, grid)
    header = (directory/'result.json').read_bytes()
    require(sha256(header).hexdigest() == digest == prior.CROSSED[grid], 'Different crossings')
    files = json.loads(header)['files']
    rows = []
    for i in range(0, 144, 16):
        name = f'{i}.json'
        raw = (directory/name).read_bytes()
        require(sha256(raw).hexdigest() == files[name], 'Changed simulated costs')
        rows.extend(json.loads(raw))
    result = {}
    for (ref, choices, actual), (old, margins), cross in zip(real, forecasts, rows, strict=True):
        root = ref['root']
        require(ref == old and bool(root) == bool(margins) and len(actual) == 3
                and cross['root'] == root, 'Mismatched forks')
        a, b = map(str, root['moves']) if root else ('-1', '-1')
        x, z = (np.array(margins[h])/2 if root else np.zeros(4) for h in ('one', 'two'))
        require(str(choices['four_one']) == (b if sum(x) > 0 else a)
                and str(choices['two']) == (b if z[0]+z[3] > 0 else a), 'Changed fixed decision')
        require(all(r[m]['kind'] == 'terminal' and r[m]['winner'] in ('corp', 'runner')
                    for r in actual for m in (a, b)), 'Incomplete outcome')
        gain = sum(int(r[b]['winner'] == 'runner')-int(r[a]['winner'] == 'runner') for r in actual)
        result[ref['corp'], ref['index']] = x, z, gain/3, bool(root), simulated_cost(ref, cross['paths'])
    require(len(result) == 432, 'Incomplete grid')
    return result


def development(folder):
    import turn_precision as prior
    from turn_factor_score import PAIRS
    pin(prior.report(folder), '741d716767b0280c7aeac1d7d1f005cfac046f62db652f25adf49b3d373a1f81')
    grids = [read_grid(folder, side) for side in ('a', 'b')]
    require(sum(row[3] for grid in grids for row in grid.values()) == 817, 'Unexpected coverage')

    def group(foes):
        strata = []
        for grid in grids:
            for foe in foes:
                for i, j in PAIRS['both']:
                    rows = []
                    for k in range(144):
                        x, z, payoff, eligible, (early, late) = grid[foe, k]
                        rows.append((x[i], x[j], sum(x), z[i]+z[j], payoff, eligible,
                                     early[i]+early[j], sum(early), late[i]+late[j]))
                    strata.append(rows)
        first, second, broad, deep, outcome, active, *costs = np.moveaxis(np.array(strata), -1, 0)
        return compare(first, second, broad, deep, outcome, active.astype(bool), costs, seed=1208)

    return {name: group(foes) for name, foes in [('transfer', prior.FIELD[:2]),
                                                 *((f, (f,)) for f in prior.FIELD)]}


def historical(folder):
    """Fixed private worlds. Calibrate each horizon only on E1409's fitting data."""
    import depth_budget as old
    from span_window import _bind
    active, scores, coverage = old.read(folder)
    # Authenticate the inputs against the complete original report without
    # decoding the 20 archived sets of trajectories a second time.
    report = _bind(old.study, read=lambda _: (active, scores, coverage.copy()))(folder)
    pin(report, 'da0b62b79e13b3209aa715fb3c2c63d679ecc1ff05c6c351e7079ba87cb52c1e')
    gap = scores[:, :, 1]-scores[:, :, 0]
    held = np.tile(np.arange(430), 4) % 3 == 0
    pairs = list(old.allocations(2))
    first, second = [np.stack([gap[initial[k], held, 0] for _, initial, _ in pairs]) for k in (0, 1)]
    x, y = old.design(gap, 2)
    shallow, labels = old.design(gap, 0)
    broad = (shallow[:, held] @ report['breadth']['coefficients'])[[s for s, _, _ in pairs]]
    deep = x[:, held] @ report['depth']['coefficients']
    require(np.array_equal(y, labels[[s for s, _, _ in pairs]])
            and report['depth']['first_only_coefficient'] > 0, 'Mismatched continuation labels')
    matrices = [v.reshape(-1, 144) for v in (first, second, broad, deep, y[:, held],
                                            np.broadcast_to(active[held], deep.shape))]
    result = compare(*matrices, seed=1262)
    for name, arm in [('broad', 'breadth'), ('deep', 'depth')]:
        check = report[arm]['versus_favorite']['points']
        for key in ('mean', 'interval95'):
            require(np.allclose(result['win_pp'][name][key], check[key], rtol=0, atol=1e-12),
                    'Different fixed-budget scores')
    return result


if __name__ == '__main__':
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Use CPU only')
    folder = Path('.neural').resolve(strict=True)
    print(json.dumps(dict(development=development(folder), historical=historical(folder)),
                     sort_keys=True, allow_nan=False))
