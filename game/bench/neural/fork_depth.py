"""E1326. What can more rollouts buy for a turn-level value comparison?

The five continuation draws condition on the same hidden deal. They are
offline measurements of the critic, never policy inputs. The moment
projection requires independent new draws and unchanged marginal laws.
"""
from argparse import ArgumentParser
from itertools import combinations
import json
from pathlib import Path

import numpy as np

from checkpoint_window import require
from fork_race_results import load, original


def product(x):
    """Mean of ordered cross-draw products, without same-draw noise."""
    n = len(x)
    require(n > 1 and np.isfinite(x).all(), 'Missing independent draws')
    return (x.sum(axis=0)**2 - (x*x).sum(axis=0))/(n*(n-1))


def moments(x, y):
    """Axes are independent draws then roots. Use the last two for variance."""
    require(x.shape == y.shape and x.ndim == 2 and len(x) == 5, 'Expected five paired draws')
    bias = product(x-y)
    variance = (x[-1]-x[-2])**2/2
    floor = product(y)-bias
    return dict(bias2=bias, variance=variance, limit_gain=floor,
                **{f'gain{k}': floor-variance/k for k in (1, 4, 16, 64)})


def choose(x, y, k):
    """Score every k-subset on each remaining suffix. A wins ties."""
    require(x.shape == y.shape and x.ndim == 2 and 0 < k < len(x), 'Invalid draw allocation')
    switched = np.zeros(x.shape[1])
    change = np.zeros(x.shape[1])
    n = 0
    for fit in combinations(range(len(x)), k):
        held = [i for i in range(len(x)) if i not in fit]
        pick = x[list(fit)].sum(axis=0) < 0
        switched += pick
        change -= pick*y[held].mean(axis=0)
        n += 1
    return switched/n, 100*change/n


def report(folder, pins):
    require(len(pins) == len(set(pins)) == 8, 'Two independent complete draws required')
    index, _, active, _, scores, _, _ = load(folder, pins)
    diff = scores[:, :, 0]-scores[:, :, 1]
    require(diff.shape == (5, 1720, 3) and not diff[:, ~active].any(), 'Unmatched future')
    y = diff[:, :, -1]
    weights = np.random.default_rng(1326).multinomial(430, np.full(430, 1/430), size=10000)

    def summary(rows):
        require(rows.shape == index.shape and np.isfinite(rows).all(), 'Bad outcome')
        groups = np.bincount(index, weights=rows, minlength=430)
        boot = np.einsum('ij,j->i', weights, groups)/len(rows)
        return [float(rows.mean()), *np.quantile(boot, [.025, .975]).tolist()]

    heads = {}
    for j, name in enumerate(original.NAMES):
        x = diff[:, :, j]
        estimates = {key: summary(v) for key, v in moments(x, y).items()}
        gains, switches = {}, {}
        for k in (1, 2, 4):
            p, gains[k] = choose(x, y, k)
            switches[k] = float(p.mean())
        heads[name] = dict(estimates=estimates, switches=switches,
                           win_points={k: summary(v) for k, v in gains.items()},
                           four_minus_one=summary(gains[4]-gains[1]))
    # The direct comparison keeps the same simulated paths at both depths.
    first, second = diff[:, :, 0], diff[:, :, 1]
    a, b = moments(first, y), moments(second, y)
    depth = dict(error_reduction={key: summary(b[key]-a[key]) for key in
                                  ('gain1', 'gain4', 'gain16', 'gain64', 'limit_gain')},
                 win_points={k: summary(choose(second, y, k)[1]-choose(first, y, k)[1])
                             for k in (1, 2, 4)})
    return dict(pins=pins, active=int(active.sum()), zero_mse=summary(product(y)),
                heads=heads, two_minus_one=depth)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('pins', nargs=8)
    print(json.dumps(report(Path('.neural').resolve(), parser.parse_args().pins),
                     sort_keys=True, allow_nan=False))
