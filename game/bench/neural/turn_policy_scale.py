"""E1459. Separate oversized forecasts from poor cross-turn directions.

After turn_policy_fit.py. Fit one nonnegative shrinkage coefficient on
one half of each untouched registration fold. Predict the other half,
then swap. No recalibration reaches the game policy or its value head.
"""
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_policy_fit as experiment
from turn_policy_fit import N, VOCAB, SEEDS, source, require


def calibrate(group, x, y):
    """Keep every learner, opening and follow-up from one registration together."""
    require(x.shape == y.shape and x.ndim == 2 and np.isfinite([x, y]).all()
            and group.shape == (len(x),) and np.array_equal(np.unique(group), [0, 1]),
            'Unmatched calibration rows')
    calibrated = np.empty_like(x, dtype=float)
    scales = []
    for test in (0, 1):
        fit = group != test
        energy = np.sum(x[fit]**2)
        scale = np.clip(np.sum(x[fit]*y[fit])/energy, 0., 1.) if energy else 0.
        calibrated[~fit] = x[~fit]*scale
        scales.append(float(scale))
    return calibrated, scales


def measure(index, pred, actual):
    """Change in squared error from predicting zero, with positive sign for a gain."""
    require(index.ndim == 1 and len(index) == len(pred) and actual.shape == (5, *pred.shape)
            and len(np.unique(index % 3)) == 1, 'Changed calibration split')
    keys, group = np.unique(index, return_inverse=True)
    part = index//3 % 2
    y = actual.mean(0)
    adjusted, scales = calibrate(part, pred, y)
    dot = (pred*y).sum(-1)
    energy = (pred**2).sum(-1)
    # Every ordered pair of distinct suffix draws. Preserve signed estimates.
    repeated = ((actual.sum(0)**2-(actual**2).sum(0)).sum(-1))/20
    values = np.column_stack((repeated, dot, energy, 2*dot-energy,
                              ((2*y-adjusted)*adjusted).sum(-1)))
    # Resample registrations within each half. Refit the scalar in every
    # draw, including draws where fitting energy is zero.
    sums = np.zeros((len(keys), 5))
    np.add.at(sums, group, values)
    sizes = np.bincount(group)
    rng = np.random.default_rng(1459)
    blocks = []
    for side in (0, 1):
        use = keys//3 % 2 == side
        n = int(use.sum())
        draws = rng.multinomial(n, np.full(n, 1/n), 10000)
        blocks.append(draws @ np.column_stack((sums[use], sizes[use])))
    totals = blocks[0]+blocks[1]
    for b, other in (blocks, blocks[::-1]):
        scale = np.divide(other[:, 1], other[:, 2], out=np.zeros(len(other)), where=other[:, 2] > 0)
        scale = scale.clip(0., 1.)
        b[:, 4] = 2*scale*b[:, 1]-scale**2*b[:, 2]
    totals[:, 4] = blocks[0][:, 4]+blocks[1][:, 4]
    low, high = np.quantile(totals[:, :-1]/totals[:, -1:], [.025, .975], axis=0)
    stats = np.column_stack((values.mean(0), low, high))
    return dict(scales=scales, **dict(zip(('signal', 'dot', 'energy', 'raw', 'adjusted'), stats.tolist(),
                                          strict=True)))


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    t, layout, _ = source.training(folder)
    q = source.paired(folder, layout)
    reps = []
    for fold in range(3):
        fit = np.flatnonzero(t['match']%3 != fold)
        held = np.flatnonzero(q['ids']%N%3 == fold)
        index = q['ids'][held]%N
        require(not np.isin(t['match'][fit], index).any(), 'Leaked registration')
        forecasts = [experiment.train(t, q, fit, held, 'corrected', seed) for seed in SEEDS]
        value, planned = [np.mean(a, axis=0) for a in zip(*forecasts, strict=True)]
        changes = q['changes'][:, held]
        other = (q['kind'][held, :, None] != VOCAB).all(1)
        rows = {}
        for j, label in enumerate(('current', 'next')):
            rows[label] = measure(index, planned[:, j], changes[:, :, j])
            rows[label+'_other'] = measure(index, planned[:, j]*other, changes[:, :, j]*other)
        rows['win'] = measure(index, value[:, None], q['wins'][:, held, None])
        reps.append(rows)
    return reps


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
