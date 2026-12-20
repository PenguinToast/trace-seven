"""E789. Test a full move-by-context logit residual on E752's frozen split.

Run from game/ with one BLAS thread. Only the pinned E588 tables are read.
The gradient of log policy at zero residual is the centered move times
the seat context. Compare its full outer product to its diagonal and to
a linear readout, matching RMS log-policy movement on fit menus only.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from menu_gradient import DRAWS, PINS, advantage, reply


ARMS = ('linear', 'context', 'bilinear')
TARGETS = ('terminal', 'actor')
SEED = 752


def games(data, seat):
    """Preserve decision order within each seat and registration."""
    ids = np.flatnonzero(data['seat'] == seat)
    ids = ids[np.argsort(data['game'][ids], kind='stable')]
    keys, sizes = np.unique(data['game'][ids], return_counts=True)
    require(len(keys) > 1 and (data['count'][ids] > 1).all(), 'Incomplete voluntary games')
    result = []
    for ix in np.split(ids, sizes.cumsum()[:-1]):
        v = data['v'][ix].astype(float)
        z = data['z'][ix[0]]
        require(z in (-1, 1) and (data['z'][ix] == z).all() and (abs(v) <= 1).all(),
                'Bad game or mixed outcomes')
        result.append((ix, z-v, advantage(v, z)))
    return keys, result


def gradients(data, ix, arm, *credits):
    move = data['chosen'][ix].astype(float)
    if arm == 'linear':
        return np.stack(credits) @ move
    context = data['context'][ix].astype(float)
    if arm == 'context':
        return np.stack(credits) @ (move*context)
    require(arm == 'bilinear', 'Unknown readout')
    return np.stack([(move.T @ (w[:, None]*context)).ravel() for w in credits])


def metric(data, ix, arm, basis):
    """Project independent draws before forming their second moment.

    Each projected row j is draw.T @ basis[j] @ context for the full
    head. Tile the outer products so a long game cannot allocate a
    decisions-by-36864 table. No feature-by-feature metric is needed.
    """
    result = np.zeros((len(basis), len(basis)))
    for start in range(0, len(ix), 128):
        rows = ix[start:start+128]
        draw = data['draw'][rows].astype(float)
        if arm != 'linear':
            context = data['context'][rows].astype(float)
            if arm == 'context':
                draw *= context
            else:
                draw = (draw[:, :, None]*context[:, None, :]).reshape(len(rows), -1)
        projected = draw @ basis.T
        result += projected.T @ projected
    return result


def fitted(train, weights, arm):
    """Return per-registration coefficients of each RMS-normalized fit."""
    basis = None
    sizes = np.zeros(weights.shape[1])
    for data, groups in train:
        for i, (ix, _, actor) in enumerate(groups):
            direction, = gradients(data, ix, arm, actor)
            if basis is None:
                basis = np.zeros((len(groups), len(direction)))
            basis[i] += direction
            sizes[i] += len(ix)
    moments = np.zeros((len(basis), len(basis), len(basis)))
    for data, groups in train:
        for i, (ix, _, _) in enumerate(groups):
            moments[i] += metric(data, ix, arm, basis)

    # The same resampled counts choose the gradient, the normalization
    # menus and their multiplicities. Process small blocks of bootstraps.
    scaled = np.empty_like(weights, dtype=float)
    for start in range(0, len(weights), 256):
        w = weights[start:start+256]
        gram = (w @ moments.reshape(len(basis), -1)).reshape(-1, len(basis), len(basis))
        second = np.einsum('bi,bij,bj->b', w, gram, w)
        n = w @ sizes
        require((n > 0).all() and (second > 0).all() and np.isfinite(second).all(), 'Degenerate fit')
        scaled[start:start+len(w)] = w / np.sqrt(second/n)[:, None]
    return basis, scaled


def evaluate(tables, seat, arm, weights):
    """Score both directions without constructing a full matrix per draw."""
    folds, keys = [], []
    require(len(weights) == 2 and len(weights[0]) == len(weights[1]), 'Expected paired draws')
    for i in (0, 1):
        fold = []
        for table in tables:
            ids, groups = games(table[i], seat)
            if not fold:
                keys.append(ids)
            require(np.array_equal(ids, keys[i]) and len(ids) == weights[i].shape[1],
                    'Different registrations')
            fold.append((table[i], groups))
        folds.append(fold)
    require(len(keys) == 2 and not np.intersect1d(*keys).size, 'Overlapping folds')
    sizes = np.empty((2, len(tables), len(weights[0])))
    scores = np.empty((2, *sizes.shape))
    for i, test in enumerate(folds):
        basis, scaled = fitted(folds[1-i], weights[1-i], arm)
        for j, (data, groups) in enumerate(test):
            sizes[i, j] = weights[i] @ [len(ix) for ix, _, _ in groups]
            # Two small cross-Gram matrices per job, one for each target.
            cross = np.stack([gradients(data, ix, arm, z, a) @ basis.T for ix, z, a in groups])
            for t in range(len(TARGETS)):
                scores[t, i, j] = np.einsum('bi,bi->b', weights[i] @ cross[:, t], scaled)
    return sizes, dict(zip(TARGETS, 1000*scores, strict=True))


def summarize(scores, sizes):
    def stats(x):
        pooled = x.sum((0, 1))/sizes.sum((0, 1))
        return dict(mean=float(pooled[0]), paired95=np.quantile(pooled[1:], [.025, .975]).tolist(),
                    test_lanes=(x[:, :, 0].sum(1)/sizes[:, :, 0].sum(1)).tolist(),
                    test_jobs=(x[:, :, 0].sum(0)/sizes[:, :, 0].sum(0)).tolist())
    return {**{k: stats(x) for k, x in scores.items()},
            **{'bilinear_minus_'+k: stats(scores['bilinear']-scores[k]) for k in ARMS[:2]}}


def report():
    tables = []
    for job, pin in PINS.items():
        lanes, _ = reply.read(job, reply.DEST/(job+'.npz'), pin)
        for data in lanes:
            for unused in ('mean', 'mass'):
                del data[unused]
        tables.append(lanes)
    rng = np.random.default_rng(SEED)
    weights = []
    for i in (0, 1):
        n = len(reply.games(i))
        weights.append(np.vstack([np.ones(n), rng.multinomial(n, np.full(n, 1/n), size=DRAWS)]))
    result = dict(pins=PINS, draws=DRAWS, seed=SEED, games=sum(len(w[0])*len(tables) for w in weights))
    for seat, name in enumerate(reply.SIDES):
        sizes, scores = None, {}
        for arm in ARMS:
            count, scores[arm] = evaluate(tables, seat, arm, weights)
            require(sizes is None or np.array_equal(count, sizes), 'Different score populations')
            sizes = count
        result[name] = dict(choices=int(sizes[:, :, 0].sum()),
                            **{t: summarize({k: v[t] for k, v in scores.items()}, sizes) for t in TARGETS})
    return result


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
