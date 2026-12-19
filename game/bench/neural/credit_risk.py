"""E548. Noise and bias of same-seat credit along a fixed sibling update.

From game/ run python -B bench/neural/credit_risk.py .neural/update-e510
with one BLAS thread. Use the existing four score tables only.

The estimand is a scalar projection on an independently trained sibling's
logit change. Estimate the error of a mean of 430 whole-game contributions
against the expected terminal projection. This approximates independent
draws from the training mixture. Actual deal lists are fixed. The sibling
directions, features and per-lane normalizers are held fixed throughout.
"""
import argparse
from hashlib import file_digest
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bootstrap_alignment as data
from dual_report import require
import runner_trace


GAMES = 430
TABLES = {
    'curve-a': 'd07569768a325dd1a33a44142ce44df54b94254440b57e837be89529d42f2607',
    'curve-b': '877164f414c8d489b86622e63b561297c93402aeaea95117ad2c3da4809cdd09',
    'ppo-428-a': '7b5a31bee64766d21c0300b0bbf6ca06a260701c774058057f49d94870f56156',
    'ppo-428-b': '38c9e06eca23a8d4b05fe4a639f1f75578151a6d1919358a34c6671a50c1648a',
}


def contributions(rows, runner):
    """Columns per game keep the paired outcome, credit and displacements together."""
    games, _, d, v, first, second, z, a, _ = rows.T
    ids = games.astype(int)
    require(np.array_equal(ids, games) and np.all(np.diff(ids) >= 0)
            and np.array_equal(np.unique(ids), np.arange(GAMES)), 'Wrong game ordering')
    signals = dict(base=a, shifted=a+.2*(second-first))
    if runner:
        carry = 0.
        longer = np.empty_like(a)
        for i in reversed(range(len(a))):
            if i+1 == len(a) or ids[i] != ids[i+1]:
                carry = 0.
            carry = first[i]-v[i]+runner_trace.RATE*carry
            longer[i] = runner_trace.GAIN*carry
        signals['extended'] = longer
    signals.update(terminal=z-v, zero=np.zeros_like(a))
    scale = 1000 * GAMES / len(rows)
    return {name: scale*np.bincount(ids, weights=d*values) for name, values in signals.items()}


def estimate(x, y, counts):
    """Cross-game U-statistic for squared bias, plus sampling variance.

    x and y contain one complete contribution per game. counts has one row
    per resample, including the sample itself. Never drop a negative result.
    """
    x, y = np.asarray(x, float), np.asarray(y, float)
    n = len(x)
    require(n >= 2 and x.shape == y.shape == (n,) and counts.ndim == 2 and counts.shape[1] == n
            and counts.dtype.kind in 'iu' and np.all(counts >= 0) and np.all(counts.sum(1) == n)
            and np.isfinite(x).all() and np.isfinite(y).all(), 'Invalid game contributions or weights')
    residual = x-y
    sx, xx, sd, dd = (counts @ np.column_stack((x, x*x, residual, residual*residual))).T
    bias2 = (sd*sd-dd)/(n*(n-1))
    variance = (xx-sx*sx/n)/(n*(n-1))
    return dict(projection=sx/n, gap=sd/n, squared_bias=bias2,
                variance=variance, risk=bias2+variance)


def summary(lanes, weights):
    """Average risks across lanes, never cancel opposite biases across siblings."""
    first = lanes[0]
    require(all(list(lane) == list(first) for lane in lanes), 'Different treatment menus')
    scores = {}
    per_lane = {}
    for name in first:
        metrics = [estimate(lane[name], lane['terminal'], weights) for lane in lanes]
        scores[name] = {k: np.mean([m[k] for m in metrics], axis=0) for k in metrics[0]}
        per_lane[name] = np.array([m['risk'][0] for m in metrics])
    result = {}
    for name, estimates in scores.items():
        item = result[name] = {k: float(v[0]) for k, v in estimates.items()}
        item['lane_risk'] = per_lane[name].tolist()
        if name != 'base':
            diff = estimates['risk'] - scores['base']['risk']
            item['minus_base'] = float(diff[0])
            item['lane_minus_base'] = (per_lane[name]-per_lane['base']).tolist()
            # Only a sensitivity measure. The squared bias is degenerate
            # near zero and the held-out directions are estimated as pairs.
            item['resample_sd'] = float(diff[1:].std(ddof=1))
    return result


def report(folder):
    # Sample the same registration indices across learners and alternatives.
    rng = np.random.default_rng(548)
    draws = rng.multinomial(GAMES, np.full(GAMES, 1/GAMES), size=2500)
    weights = np.vstack((np.ones(GAMES, dtype=draws.dtype), draws))
    results = {}
    for name, jobs in [('E398', data.SOURCES['cloud-curve-e398']), ('E428', data.ORDERED)]:
        for job in jobs:
            with (folder/f'{job}-1.npz').open('rb') as file:
                require(file_digest(file, 'sha256').hexdigest() == TABLES[job], 'Changed score table')
        lanes = data.load(folder, jobs)
        sample = results[name] = dict(jobs=jobs, games=GAMES*len(lanes))
        for side, seat in enumerate(('corp', 'runner')):
            sample[seat] = summary([contributions(lane[side], bool(side)) for lane in lanes], weights)
            sample[seat]['choices'] = sum(len(lane[side]) for lane in lanes)
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
