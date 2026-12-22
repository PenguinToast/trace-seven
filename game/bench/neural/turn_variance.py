"""E1335. Learn a zero-mean action control for long-horizon policy credit.

Run from operator game/ with the four E1232 files, one BLAS thread
and CUDA disabled. This concerns the initial, unclipped policy gradient
on the reconstructed draw bins. No policy is trained or evaluated.
"""
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import opening_value

NAMES = ('gae', 'one', 'two')
MODES = ('plain', 'menu', 'action')


def design(lengths, z, mass, chosen):
    """One row per legal logit. Sum over sampled actions gives zero in expectation."""
    n = len(lengths)
    require(n and lengths.ndim == 1 and chosen.shape == (n,) and (lengths > 1).all()
            and (chosen >= 0).all() and (chosen < lengths).all()
            and z.ndim == 2 and z.shape[0] == lengths.sum() == len(mass)
            and mass.ndim == 1 and (mass >= 0).all(), 'Invalid action table')
    rows = np.repeat(np.arange(n), lengths)
    start = np.r_[0, np.cumsum(lengths[:-1], dtype=np.int64)]
    picked = start+chosen
    require((mass[picked] > 0).all() and np.allclose(np.add.reduceat(mass, start), 1., atol=1e-12, rtol=0),
            'Invalid draw probabilities')
    p = mass[:, None]
    mean = np.add.reduceat(p*z, start, axis=0)
    score = -p.copy()
    score[picked] += 1.
    # q = b(menu) + w @ (z[a]-mean). Subtract score*q(chosen)
    # and restore sum_a p[a] score(a)*q(a) for each legal logit.
    state = np.column_stack((np.ones(n), mean))
    delta = z-mean[rows]
    controls = np.column_stack((score*state[rows], score*delta[picked][rows]-p*delta))
    return start, rows, score, controls


def batches(data, labels, fit):
    n = data['n'].astype(np.int64)
    offsets = np.r_[0, np.cumsum(n)]
    use = (data['match'] % 3 != 0) == fit
    for first in range(0, len(n), 768):
        last = min(first+768, len(n))
        ix = first+np.flatnonzero(use[first:last])
        if not len(ix):
            continue
        take = slice(offsets[first], offsets[last])
        legal = np.repeat(use[first:last], n[first:last])
        z = data['z'][take][legal].astype(np.float64)
        p = data['p'][take][legal].astype(np.float64)
        starts, groups, score, controls = design(n[ix], z, p, data['chosen'][ix])
        yield ix, starts, z, score*labels[ix][groups], controls


def solve(data, labels):
    width = data['z'].shape[1]
    size = 1+2*width
    gram = np.zeros((size, size))
    target = np.zeros((size, labels.shape[1]))
    for _, _, _, y, d in batches(data, labels, True):
        gram += d.T@d
        target += d.T@y
    # Same penalty in both models. The menu-only estimator is nested.
    ridge = np.trace(gram[:width+1, :width+1])/64
    require(np.isfinite(gram).all() and ridge > 0, 'Unusable controls')
    gram += ridge*np.eye(size)
    weights = np.zeros((size, 2, labels.shape[1]))
    for j, k in enumerate((width+1, size)):
        weights[:k, j] = np.linalg.solve(gram[:k, :k], target[:k])
    return weights.reshape(size, -1), float(ridge)


def energy(data, labels, fit):
    # In addition to logit energy, project through the shared final
    # readout and sum over a whole game before squaring. Retain within-
    # game correlation between decisions, including the same turn.
    nh, nm = len(NAMES), len(MODES)
    games = np.zeros((4*430, nh*nm, data['z'].shape[1]))
    logits = np.zeros((4*430, nh*nm))
    for ix, starts, z, y, d in batches(data, labels, False):
        indices = data['game'][ix].astype(np.int64)
        corrections = (d@fit).reshape(len(y), nm-1, nh)
        adjusted = np.concatenate((y[:, None], y[:, None]-corrections), 1).reshape(len(y), -1)
        np.add.at(logits, indices, np.add.reduceat(adjusted**2, starts, axis=0))
        # Contiguous segments per game within each chunk.
        bounds = np.r_[0, 1+np.flatnonzero(indices[1:] != indices[:-1])]
        ends = np.r_[starts[bounds[1:]], len(y)]
        for j, end in zip(bounds, ends, strict=True):
            area = slice(starts[j], end)
            games[indices[j]] += adjusted[area].T@z[area]
    check = np.arange(4*430).reshape(4, 430)[:, ::3]
    return {k: x[check].reshape(4, 144, nm, nh) for k, x in
            (('logits', logits), ('readout', np.sum(games**2, axis=2)))}


def ratios(x, draws):
    require(x.shape == (4, 144, 3, 3) and np.isfinite(x).all(), 'Wrong test rows')

    def ratio(a, b):
        aa, bb = a.sum(0), b.sum(0)
        estimates = (draws@aa)/(draws@bb)
        require(np.isfinite(estimates).all(), 'Missing denominator')
        return dict(ratio=float(aa.sum()/bb.sum()), interval=np.quantile(estimates, [.025, .975]).tolist(),
                    by_learner=(a.sum(1)/b.sum(1)).tolist())

    fields = {}
    for j, key in enumerate(NAMES):
        plain, menu, action = x[..., j].transpose(2, 0, 1)
        fields[key] = dict(menu_to_plain=ratio(menu, plain), action_to_plain=ratio(action, plain),
                           action_to_menu=ratio(action, menu), action_to_gae=ratio(action, x[:, :, 0, 0]),
                           plain_to_gae=ratio(plain, x[:, :, 0, 0]))
    return fields


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU only')
    data, _, targets, logged, _ = opening_value.dataset(folder)
    fit = data['match'] % 3 != 0
    require(fit.sum() == 68420 and (~fit).sum() == 33396
            and np.all(data['game'] % 430 == data['match']), 'Changed E1232 split')
    labels = np.column_stack([targets[k] for k in NAMES]).astype(float)
    fit_weights, ridge = solve(data, labels)
    energies = energy(data, labels, fit_weights)
    draws = np.random.default_rng(1335).multinomial(144, np.full(144, 1/144), 10000)
    return dict(ridge=ridge, mismatch=int((logged != data['chosen']).sum()),
                held_mismatch=int((logged[~fit] != data['chosen'][~fit]).sum()),
                **{k: ratios(v, draws) for k, v in energies.items()})


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
