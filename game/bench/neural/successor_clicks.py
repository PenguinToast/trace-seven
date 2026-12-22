"""E1440. Predict transitions separately by visible Runner clicks remaining.

Run successor_clicks.py under E1436's environment from operator game/.
Use one head for each of 1, 2, 3 and 4+ clicks. A transition may skip
heads, replenish clicks, end the game or cross a public turn boundary.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import successor_credit as base
import successor_window as windows

C = 4


def clocks(state):
    clicks = np.sinh(state[:, base.menu.capture.STATES.index(14)])
    require(np.isfinite(clicks).all() and (clicks >= .99).all()
            and np.allclose(clicks, np.rint(clicks)), 'Expected positive visible clicks')
    return np.minimum(np.rint(clicks).astype(int), C)-1


def solve(context, action, game, turn, residual, clock, seed):
    """Project onto the observed successor clock in fitting games only."""
    delta, jump, _, direct, _ = base.edges(game, turn, residual)
    n, a = len(turn), action.shape[1]
    k = context.shape[1]+1
    require(clock.shape == (n,) and set(clock) == set(range(C)), 'Missing current clock')
    features, scale, design, grams = [], [], [], []
    for c in range(C):
        mask = clock == c
        x, sd, z, gram = base.basis(context[mask], action[mask])
        features.append(x)
        scale.append(sd)
        design.append(z)
        grams.append(gram)
    x = np.empty((n, k))
    for c in range(C):
        x[clock == c] = features[c]
    # Put all state coefficients first. Unobserved action deviations
    # always average to zero. No successor is assumed to cost one click.
    rhs = np.zeros((C*(k+a), 2+4*C*k))
    perm = base.shuffle_indices(turn, clock, jump, np.random.default_rng(seed))
    for c in range(C):
        ix = np.flatnonzero(clock == c)
        z = design[c]
        out = np.zeros((k+a, rhs.shape[1]))
        out[:, :2] = z.T@np.column_stack((delta[ix], direct[ix, 1]))
        for h, order in enumerate((np.arange(n), perm)):
            for step in (0, 1):
                local = np.flatnonzero(jump[ix] == step)
                next_row = order[ix[local]]+1
                for dest in np.unique(clock[next_row]):
                    active = clock[next_row] == dest
                    j = 2+((2*h+step)*C+dest)*k
                    out[:, j:j+k] = z[local[active]].T@x[next_row[active]]
        fitted = np.linalg.solve(grams[c], out)
        rhs[c*k:(c+1)*k] = fitted[:k]
        rhs[C*k+c*a:C*k+(c+1)*a] = fitted[k:]
    same, new, control, shifted = np.split(rhs[:, 2:], 4, axis=1)
    model = base.compose(rhs[:, 0], same, new)
    shuffled = base.compose(rhs[:, 0], control, shifted)
    raw = np.column_stack((rhs[:, :2], model, shuffled[:, 1]))[C*k:].reshape(C, a, 5)
    return raw/np.stack(scale)[:, :, None]


def fit(data, clock, slot, held):
    idx, context, action, _ = base.training(data, slot, held)
    w = solve(context, action, data['game'][idx], data['turn'][idx], data['terminal'][idx],
              clock[idx], [1440, slot, held])
    offsets = np.r_[0, data['n'].cumsum()]
    gram = np.zeros((5, 5))
    for c in range(C):
        ix = idx[clock[idx] == c]
        n = data['n'][ix]
        start = np.r_[0, n.cumsum()[:-1]]
        rows = np.arange(n.sum())+np.repeat(offsets[ix]-start, n)
        p = data['p'][rows, None].astype(float)
        f = data['z'][rows].astype(float)@w[c]
        f -= np.repeat(np.add.reduceat(f*p, start, axis=0), n, axis=0)
        gram += (f*p).T@f
    gram /= len(idx)
    sd = np.sqrt(gram.diagonal())
    require(np.isfinite(gram).all() and (sd > 0).all(), 'Degenerate phase fit')
    res = dict(zip(('immediate', 'direct2', 'model1', 'model2', 'shuffle2'),
                   np.moveaxis(.1*w/sd, 2, 0), strict=True))
    reference, _ = base.fit(data, slot, held)
    res['global2'] = np.tile(reference['model2'], (C, 1))
    return res, dict(rows=np.bincount(clock[idx]).tolist(),
                     horizon_cos=float(gram[2, 3]/sd[2]/sd[3]))


def report(folder):
    data = base.inputs(folder)
    clock = clocks(data['state'])
    reports = []
    for held in range(3):
        slots, info = zip(*(fit(data, clock, slot, held) for slot in range(4)), strict=True)
        outcome = windows.measure(data, slots, held=held, phase=clock,
                                  extra=(('model2', 'global2'), ('model2', 'model1')))
        reports.append(dict(fits=info, window=outcome))
    return reports


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve(strict=True)), sort_keys=True, allow_nan=False))
