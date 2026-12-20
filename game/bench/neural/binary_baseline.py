"""E746. Can confidence predict the high variance part of binary actor credit?

Fit on E510 excluding all E581 matchups. Check on E581 branch pairs and
unseen registration groups of E510/E516. No new simulation or updates.
"""
from pathlib import Path
import sys
import json

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import branch_credit as fork
from phase_signal import load, GAMES, ORDERED, SIDES, SOURCES, advantage, require


ROOT = Path('.neural/update-e510')
TEST = np.arange(GAMES) < 112
# E610 and E453c: slots 249 and 7 have the same identities and copy counts.
FIT = ~TEST & (np.arange(GAMES) != 249)
MODES = ('ordinary', 'value', 'confidence')


def features(v, p):
    """A single prediction at the menu, exactly symmetric under action exchange."""
    require(v.shape == p.shape and (np.abs(v) <= 1).all() and ((0 <= p) & (p <= 1)).all(),
            'Invalid value or binary probability')
    level = np.stack([np.ones_like(v), v, v*v, v**3], 1)
    concentration = (2*p[:, None]-1)**2
    return np.hstack((level, level*concentration, level*concentration**2))


def history(rows, side):
    active = rows[(rows[:, 1] == side) & (rows[:, 2] > 1)]
    require(len(active) > 0 and active[0, 4] in (-1, 1) and np.all(active[:, 4] == active[0, 4]),
            'Missing signed result')
    v, p = active[:, 5:7].T
    a = advantage(v, active[0, 4]).astype(np.float32).astype(float)
    return active, a, active[:, 2] == 2


def equations(rows, side):
    active, a, take = history(rows, side)
    x = features(active[take, 5], active[take, 6])
    weighted = x.T * (1-active[take, 6])**2
    return np.column_stack((weighted @ x, weighted @ a[take]))


def fit(stats):
    require(stats.shape == (12, 13), 'Bad sufficient statistics')
    ridge = stats[:, :12] + .05*np.diag(np.diag(stats[:, :12]))
    out = np.zeros((12, 3))
    for k, width in enumerate((4, 12), 1):
        out[:width, k] = np.linalg.solve(ridge[:width, :width], stats[:width, -1])
    return out


def adjusted(v, p, coeff):
    # Limit movement to signed return support. No action label is supplied.
    return (v[:, None]+features(v, p)@coeff).clip(-1, 1)-v[:, None]


def ending(rows, side, models):
    active, a, take = history(rows, side)
    credit = np.repeat(a[:, None], 3, axis=1)
    x = active[take]
    credit[take] -= adjusted(x[:, 5], x[:, 6], models[side])
    gradient = ((1-x[:, 6, None])*credit[take])**2
    # Includes non-binary menus in the game-level projection. Column 8 is
    # centered movement from a different lane's update at the same parent.
    return np.stack((np.full(3, len(x)), gradient.sum(0), active[:, 8] @ credit))


def ratio(mass):
    require(np.isfinite(mass).all() and (mass[:, 0] > 0).all(), 'Invalid energy')
    pct = 100*(mass[:, 1:]/mass[:, 0, None]-1.)
    change = pct[:, 1]-pct[:, 0]
    def report(x):
        return [float(x[0]), *np.quantile(x[1:], [.025, .975]).tolist()]
    return dict(value=report(pct[:, 0]), confidence=report(pct[:, 1]), incremental=report(change))


def paired(rows, coeff, rng):
    p = np.array([r[2] for r in rows])
    v = np.array([r[3] for r in rows])
    a = np.array([[fork.targets(f, w)[0] for f, w in zip(future, z, strict=True)]
                  for *_, future, z in rows]).reshape(-1, 2, 2) - v[:, None, None]
    cluster = {}
    ids = [cluster.setdefault(r[0], len(cluster)) for r in rows]
    result = np.array([row[5] for row in rows]).reshape(-1, 2, 2)
    energy = []
    for baseline in adjusted(v, p, coeff).T:
        estimate = fork.parts(p, a-baseline[:, None, None], result)
        energy.append(np.bincount(ids, weights=estimate['energy']))
    return ratio(weights(len(cluster), rng) @ np.stack(energy, axis=1))


def weights(n, rng):
    return np.vstack([np.ones(n), rng.multinomial(n, np.full(n, 1/n), 4000)])


def report():
    stats = load(ROOT, ORDERED, measure=equations)
    models = [fit(x) for x in stats[:, FIT].sum((0, 1))]
    rng = np.random.default_rng(746)
    roots = list(fork.records())
    out = {s: dict(branch=paired([r for r in roots if r[1] == s], model, rng))
           for s, model in zip(SIDES, models, strict=True)}
    draws = weights(int(TEST.sum()), rng)
    for key, jobs in [('E510', ORDERED), ('E516', SOURCES['cloud-curve-e398'])]:
        data = load(ROOT, jobs, measure=lambda rows, side: ending(rows, side, models))[:, TEST]
        for k, seat in enumerate(SIDES):
            games = data[:, :, k]
            projected = sum(draws @ (x*x) - (draws @ x)**2/TEST.sum() for x in games[:, :, 2])
            out[seat][key] = dict(binary=int(games[:, :, 0, 0].sum()),
                                  energy=ratio(draws @ games[:, :, 1].sum(0)), projected=ratio(projected))
    return out


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
