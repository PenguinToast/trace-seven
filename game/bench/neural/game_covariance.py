"""E574. Does preconditioning on whole-game covariance improve terminal alignment?

From game/ run python -IB bench/neural/game_covariance.py with NumPy and
one BLAS thread. Read the two frozen E547 captures only. Reuse E548's
centred, seat-visible action features and resampling scheme. Signed outcomes
are labels for credit and scoring, never policy features.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import readout_direction as base


def directions(gradients, weights):
    """Refit unit ordinary and preconditioned directions on each weighted sample.

    For centered rows X, repeated with the bootstrap multiplicities, the
    inverse of .5 cov(g) + .5 trace(cov(g))/d I is proportional to the
    inverse of X.T X + r I with r = trace(X.T X)/d. Use the smaller
    game-space solve. Its positive scalar factor cancels on normalization.
    """
    g = np.asarray(gradients, dtype=np.float64)
    w = np.asarray(weights)
    require(g.ndim == w.ndim == 2 and g.shape[0] == w.shape[1] > 1 and g.shape[1] > 0
            and len(w) and np.isfinite(g).all() and w.dtype.kind in 'iu'
            and (w >= 0).all() and (w.sum(1) == len(g)).all(), 'Invalid whole-game sample')
    out = []
    for start in range(0, len(w), 64):
        batch = w[start:start+64].astype(np.float64)
        mean = (batch @ g)/len(g)
        # Subtract a sampled row before centering. A collapsed resample
        # must have exactly zero variance, even for an inexact decimal.
        offsets = g-g[np.argmax(batch, axis=1), None, :]
        center = np.einsum('bn,bnd->bd', batch, offsets)/len(g)
        x = np.sqrt(batch[:, :, None])*(offsets-center[:, None, :])
        gram = x @ x.transpose(0, 2, 1)
        ridge = gram.trace(axis1=1, axis2=2)/g.shape[1]
        require(np.isfinite(ridge).all() and (ridge > 0).all(), 'Degenerate game covariance')
        diag = np.arange(len(g))
        gram[:, diag, diag] += ridge[:, None]
        coef = np.linalg.solve(gram, x @ mean[:, :, None])
        adjusted = mean-(x.transpose(0, 2, 1) @ coef)[:, :, 0]
        pair = np.stack((mean, adjusted), axis=1)
        norms = np.linalg.norm(pair, axis=2, keepdims=True)
        require(np.isfinite(norms).all() and (norms > 0).all(), 'Undefined policy direction')
        out.append(pair/norms)
    return np.concatenate(out)


def eligible(adjusted, difference):
    """Predeclared screen. Both held-out signs and the paired lower bound matter."""
    return (min(adjusted['test_lanes']) > 0 and min(difference['test_lanes']) > 0
            and difference['paired95'][0] > 0)


def crossfit(lanes, draws=base.DRAWS):
    require(len(lanes) == 2 and type(draws) is int and draws > 0, 'Expected two folds and resamples')
    require(not np.intersect1d(lanes[0][0], lanes[1][0]).size, 'Overlapping training and test games')
    rng = np.random.default_rng(base.SEED)
    fits = []
    for keys, sizes, names, vectors in lanes:
        n = len(keys)
        require(keys.shape == sizes.shape == (n,) and n > 1 and len(np.unique(keys)) == n
                and sizes.dtype.kind in 'iu' and (sizes > 0).all()
                and names.count('ordinary') == 1 and vectors.ndim == 3
                and vectors.shape[:2] == (n, len(names)+1) and np.isfinite(vectors).all(),
                'Missing, duplicate or malformed game')
        # Row zero uses the unresampled lane. The same game multiplicities
        # train both arms and score the opposite fold's two directions.
        sample = rng.multinomial(n, np.full(n, 1/n), size=draws)
        w = np.vstack((np.ones(n, dtype=np.int64), sample))
        fit = directions(vectors[:, names.index('ordinary')], w)
        fits.append((fit, w @ vectors[:, -1], w @ sizes))
    totals, counts = [], []
    for i, (_, terminal, size) in enumerate(fits):
        totals.append(1000*np.einsum('baw,bw->ba', fits[1-i][0], terminal))
        counts.append(size[:, None])
    pooled = sum(totals)/sum(counts)
    by_test = np.stack([score[0]/size[0] for score, size in zip(totals, counts, strict=True)])

    def summary(values, test):
        return dict(mean=float(values[0]), test_lanes=test.tolist(),
                    paired95=np.quantile(values[1:], [.025, .975]).tolist())

    ordinary = summary(pooled[:, 0], by_test[:, 0])
    adjusted = summary(pooled[:, 1], by_test[:, 1])
    diff = summary(pooled[:, 1]-pooled[:, 0], by_test[:, 1]-by_test[:, 0])
    return dict(games=[len(l[0]) for l in lanes], choices=[int(c[0, 0]) for c in counts],
                ordinary=ordinary, preconditioned=adjusted, difference=diff,
                trial_candidate=eligible(adjusted, diff))


def report(folder):
    captures = [base.load(folder, i) for i in range(2)]
    result = dict(captures=[pin for _, pin in base.PINS], seed=base.SEED, draws=base.DRAWS,
                  isotropic_share=.5,
                  note='Unit directions from per-game sums of ordinary .8 actor gradients. '
                  'Score 1000 times terminal projection per voluntary choice on the other lane. '
                  'Paired whole-game percentile bootstrap refits mean and covariance on each draw. '
                  'Trial requires positive adjusted score and gain in both folds and a strictly '
                  'positive pooled lower bound on gain. Frozen linear residual only, no win estimate.')
    for seat, side in enumerate(base.SIDES):
        result[side] = crossfit([base.vectors(data, seat) for data in captures])
    return result


if __name__ == '__main__':
    print(json.dumps(report(base.ROOT/'delta-e547'), allow_nan=False))
