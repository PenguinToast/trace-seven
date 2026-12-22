"""E1425. Can an opening-conditioned choice of goal improve two-turn execution?

Use the same inputs as goal_window.py on CPU. Only one window at a time
is reweighted. No later observations or drawn codes enter the manager.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import goal_window as window

CODES = window.gd.CODES


def openings(s):
    """The 192 features of the policy mean move, before the opening draw."""
    n = s.data['n']
    offsets = np.r_[0, np.cumsum(n)[:-1]][s.roots]
    rows = []
    for k in range(0, len(offsets), 256):
        first = offsets[k:k+256]
        size = n[s.roots[k:k+256]]
        inside = np.arange(size.max()) < size[:, None]
        at = np.where(inside, first[:, None]+np.arange(size.max()), 0)
        p = np.where(inside, s.data['p'][at], 0.).astype(float)
        require((p.sum(1) == 1).all(), 'Invalid opening distribution')
        rows.append(np.einsum('ij,ijk->ik', p, s.data['z'][at]))
    return np.concatenate(rows)


def choose(scores):
    """Mix half uniform and half best, splitting exact ties equally."""
    top = scores == scores.max(-1, keepdims=True)
    return .5/CODES + .5*top/top.sum(-1, keepdims=True)


def fit(x, weights, residual):
    """Ridge regression of relative code returns. No holdout calibration."""
    _, a, b = weights
    require(len(x) == len(residual) == len(a) and a.shape == b.shape == (len(x), CODES)
            and np.isfinite(x).all() and np.isfinite(residual).all(), 'Invalid fitting sample')
    mu, scale = x.mean(0), x.std(0).clip(min=.01)
    design = (x-mu)/scale
    w = a*b
    y = (w-w.mean(1, keepdims=True))*residual[:, None]
    average = y.mean(0)
    # Penalize all normalized slopes at 0.1 per example. Leave the intercept alone.
    beta = np.linalg.solve(design.T@design + .1*len(x)*np.eye(x.shape[1]), design.T@(y-average))

    def policy(features):
        return choose(average + (features-mu)/scale @ beta)

    return policy, choose(average)


def returns(q, weights):
    """Integrate over draws exactly. Redraw uses the same opening distribution."""
    _, a, b = weights
    require(q.shape == a.shape == b.shape and np.isfinite(q).all() and (q >= 0).all()
            and np.allclose(q.sum(1), 1., rtol=0., atol=1e-12), 'Invalid manager distribution')
    first = (q*a).sum(1)
    return dict(first=first, held=(q*a*b).sum(1), redraw=first*(q*b).sum(1))


def compare(q, constant, weights, residual):
    y = returns(q, weights)
    fixed = returns(np.broadcast_to(constant, q.shape), weights)
    uniform = returns(np.full_like(q, 1/CODES), weights)
    diffs = dict(vs_uniform=y['held']-uniform['held'], vs_fixed=y['held']-fixed['held'],
                 vs_original=y['held']-1, vs_redraw=y['held']-y['redraw'],
                 first_vs_uniform=y['first']-uniform['first'],
                 continuation_vs_uniform=(y['held']-uniform['held'])-(y['first']-uniform['first']))
    w = y['held']
    return (dict(probabilities=q.mean(0).tolist(), fixed=constant.tolist(),
                 mass=w.mean().item(), maximum=w.max().item(), effective=float(w.sum()**2/(w@w))),
            {k: v*residual for k, v in diffs.items()})


def report(folder):
    s = window.gd.prepare(folder)
    x = openings(s)
    # E1168 stores the signed final outcome minus the pre-choice value.
    # Dividing by two converts a difference in signed return to win units.
    residual = s.residual[s.roots].astype(float)/2
    flags = s.train
    keys = s.keys[s.roots][~flags]
    out, results = {}, {}
    for name, net in zip(('goal', 'shuffle'), s.nets, strict=True):
        fitted = window.paths(s, net, fitting=True)
        manager, fixed = fit(x[flags], fitted, residual[flags])
        q = manager(x[~flags])
        # Only the scorer needs to look beyond the first menu of each test window.
        weights = window.paths(s, net)
        metadata, scores = compare(q, fixed, weights, residual[~flags])
        results[name] = scores
        out[name] = dict(metadata=metadata, estimates=window.gd.summarize(keys, scores))
    out['difference'] = window.gd.summarize(keys, {
        k: v-results['shuffle'][k] for k, v in results['goal'].items()})
    return out


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
