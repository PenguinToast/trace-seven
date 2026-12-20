"""E717. Compare E665 sibling pools to an equally distant single update.

Run from game/ with one BLAS thread. Reuse only existing CPU scores.
Transfer here means a PPO surrogate on another lane, not playing strength.
"""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_transfer as score
from dual_report import require
import sibling_pool as pool


PIN = '22a829802e769e2cfc5c88ae1b21b5a8254542fe83e37961f534cf1ad5f39148'
SEED = 717
GRID = np.linspace(0., 1., 101)
RAW, CLIPPED, KL, SAMPLED = range(4)


def divergence(d):
    """For d=q/p-1 the parent expectation is KL(parent || child)."""
    return d - np.log1p(d)


def distances(p, binary, d, endpoint, fraction):
    """KL to (1-fraction)*parent + fraction*child, per observed menu.

    Binary menus retain both probabilities. Else only one action survived.
    Subtract the centered endpoint estimate, times fraction² since the
    leading term of divergence(fraction*d) is fraction²*d²/2. This leaves
    the expectation unchanged for exact parent draws and fixes both ends.
    Also return the estimate without that control for a sensitivity check.
    """
    x = fraction*d
    sampled = divergence(x)
    corrected = sampled + fraction**2*(endpoint-divergence(d))
    mass = p[binary]
    other = -mass*x[binary]/(1-mass)
    exact = mass*sampled[binary] + (1-mass)*divergence(other)
    corrected[binary] = sampled[binary] = exact
    return corrected, sampled


def curves(before, pooled, seat):
    """One row per registration, with mixture grid followed by 2 and 4 donors."""
    mask = (before[:, 1] == seat) & (before[:, 2] > 1)
    a, b = before[mask], pooled[mask]
    ids = a[:, 0].astype(int)
    n = score.GAMES
    require(np.array_equal(np.unique(a[:, 0]), np.arange(n)), 'Incomplete seat histories')
    order = ids.argsort(kind='stable')
    credit = np.empty(len(a))
    for group in np.split(order, np.bincount(ids).cumsum()[:-1]):
        z = a[group[0], 4]
        require(z in (-1, 1) and (a[group, 4] == z).all(), 'Changed outcome')
        credit[group] = score.advantage(a[group, 5], z).astype(np.float32)
    # Column 8 in E510 is the independent sibling. Column 7 is the
    # in-sample update and must never contribute. E665 stores two and four.
    p, binary = a[:, 6], a[:, 2] == 2
    kl = np.column_stack((a[:, 13], b[:, 12:14]))
    d = np.expm1(np.column_stack((a[:, 8], b[:, 7:9])) - kl)
    q = p[:, None]*(1+d)
    require(((p > 0) & (p < 1)).all() and ((q > 0) & (q < 1)).all()
            and (kl >= -1e-12).all(), 'Invalid policy probabilities')
    merged = p[:, None]*divergence(d) + (1-p[:, None])*divergence((p[:, None]-q)/(1-p[:, None]))
    require((merged <= kl+1e-11).all() and np.allclose(merged[binary], kl[binary], atol=1e-11, rtol=1e-8),
            'Inconsistent full-menu KL')
    out = np.empty((n, len(GRID)+2, 4))
    for i, f in enumerate((*GRID, 1., 1.)):
        child = max(0, i-len(GRID)+1)
        x = f*d[:, child]
        raw = x*credit
        clipped = np.minimum(raw, x.clip(-.2, .2)*credit)
        costs = distances(p, binary, d[:, child], kl[:, child], f)
        for k, y in enumerate((raw, clipped, *costs)):
            out[:, i, k] = np.bincount(ids, y, minlength=n)
    return np.bincount(ids), out


def match(single, target, metric=KL):
    """Invert aggregate KL on each paired draw. No rewards select the radius."""
    cost, goal = single[:, :, metric], target[:, metric]
    require(np.all(np.diff(cost, axis=1) > 0) and np.all((goal >= 0) & (goal <= cost[:, -1])),
            'No monotone mixture reaching the requested KL')
    row = np.arange(len(goal))
    j = (cost < goal[:, None]).sum(1).clip(1, len(GRID)-1)
    low, high = single[row, j-1], single[row, j]
    t = (goal-low[:, metric])/(high[:, metric]-low[:, metric])
    return GRID[j-1] + t*(GRID[j]-GRID[j-1]), low+t[:, None]*(high-low)


def summarize(count, tables):
    """Condition on the trained children. Refit before pooling across lanes."""
    scale = 1000 / count

    def metrics(x):
        return {k: score.interval(scale*y) for k, y in zip(
            ('raw', 'clipped', 'kl', 'gain'),
            (x[:, RAW], x[:, CLIPPED], x[:, KL], x[:, CLIPPED]-.2*x[:, KL]), strict=True)}

    result = dict(choices=int(count[0]), full_single=metrics(sum(t[:, -3] for t in tables)))
    for name, index in (('pair', -2), ('four', -1)):
        pools = sum(t[:, index] for t in tables)
        fits = [match(t[:, :-2], t[:, index]) for t in tables]
        single = sum(x for _, x in fits)
        check = sum(match(t[:, :-2], t[:, index], SAMPLED)[1] for t in tables)
        result[name] = dict(fraction_by_lane=[f[0] for f, _ in fits], pooled=metrics(pools),
                            matched_single=metrics(single), difference=metrics(pools-single),
                            sampled_match_difference=metrics(pools-check))
    return result


def report(root):
    """Jointly resample the same 430 registration slots in every lane and seat."""
    n = score.GAMES
    draws = np.random.default_rng(SEED).multinomial(n, np.full(n, 1/n), size=score.DRAWS)
    weights = np.vstack((np.ones(n), draws))
    files = {key: pool.path(root, *key) for key in sorted(pool.KEYS)}
    h = sha256()
    for path in files.values():
        with path.open('rb') as stream:
            h.update(file_digest(stream, 'sha256').digest())
    require(h.hexdigest() == PIN, 'Changed E665 captures')
    data = {seat: {} for seat in score.SIDES}
    for key, path in files.items():
        before, pooled, _, error = pool.read(path, *key, device='cpu')
        require(error == 0, 'Parent values or behavior probabilities differ')
        for i, seat in enumerate(score.SIDES):
            count, grid = curves(before, pooled, i)
            sample = (weights @ grid.reshape(n, -1)).reshape(len(weights), *grid.shape[1:])
            data[seat][key] = weights @ count, sample
    result = {}
    for side, expected in zip(score.SIDES, (343538, 843031), strict=True):
        reports = {}
        for group, jobs in (*pool.COHORTS.items(), ('pooled', pool.JOBS)):
            keys = [key for key in files if key[0] in jobs]
            counts, samples = zip(*(data[side][key] for key in keys), strict=True)
            reports[group] = dict(lanes=keys, **summarize(sum(counts), samples))
        require(reports['pooled']['choices'] == expected, 'Incomplete score coverage')
        result[side] = reports
    return dict(captures=PIN, seed=SEED, draws=score.DRAWS, grid_intervals=len(GRID)-1, seats=result)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    raw = json.dumps(report(args.root), allow_nan=False).encode()
    with args.output.open('xb') as dest:
        dest.write(raw)
    print(sha256(raw).hexdigest())
