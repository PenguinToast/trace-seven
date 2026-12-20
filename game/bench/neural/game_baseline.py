"""E731. Can one pre-action baseline stabilize a whole game's actor gradient?

Run game_baseline.py from game/ with a single BLAS thread. E547 provides
chosen-minus-expected policy features. Fit before inspecting the other
registration indices in the E510/E516 sibling projections. No game replay.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import readout_direction as direction
from dual_report import require
from lagged_baseline import correction
from paired_credit import advantage
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load

NAMES = ('constant', 'value', 'jump', 'older', 'size', 'age', 'binary', 'binary_x_jump',
         'value_x_jump', 'value_x_size', 'value_x_age', 'value_x_binary')
MODES = ('ordinary', 'lagged', 'row', 'game')
RIDGE = .05
DRAWS = 4000


def features(value, size):
    """One seat's voluntary sequence only. No chosen option, outcome, suffix length or other seat."""
    v, m = np.asarray(value, float), np.asarray(size, float)
    require(v.ndim == 1 and len(v) and m.shape == v.shape and (abs(v) <= 1).all()
            and np.isfinite(m).all() and (m >= 2).all() and (np.floor(m) == m).all(),
            'Invalid voluntary history')
    t = np.arange(len(v))
    jump = np.diff(v, prepend=v[0])
    older = v[np.maximum(0, t-1)] - v[np.maximum(0, t-4)]
    width = np.log(m/2)
    clock = t/(t+64.)
    binary = m == 2
    return np.column_stack((np.ones(len(v)), v, jump, older, width, clock, binary, jump*binary,
                            v*jump, v*width, v*clock, v*binary))


def training_games(lane, side):
    use = np.flatnonzero(lane['seat'] == side)
    order = use[lane['game'][use].argsort(kind='stable')]
    keys, n = np.unique(lane['game'][order], return_counts=True)
    rows = {}
    for key, ix in zip(keys, np.split(order, np.cumsum(n)[:-1]), strict=True):
        v = lane['v'][ix].astype(float)
        z = lane['z'][ix]
        require(z[0] in (-1, 1) and (z == z[0]).all(), 'Inconsistent outcome')
        rows[int(key)] = (features(v, lane['count'][ix]), advantage(v, z[0]).astype(np.float32).astype(float),
                          lane['chosen'][ix].astype(float))
    return rows


def fit(games, whole, ridge=RIDGE):
    """Fit a weighted prompt regression or retain cross-time terms within each game."""
    d = len(NAMES)
    gram, rhs = np.zeros((d, d)), np.zeros(d)
    for phi, a, x in games:
        if whole:
            # Game gradient G = XᵀA. Subtracting Φw changes it by D w = XᵀΦw.
            design = x.T @ phi
            gram += design.T @ design
            rhs += design.T @ (x.T @ a)
        else:
            weighted = phi.T * (x*x).sum(1)
            gram += weighted @ phi
            rhs += weighted @ a
    scale = np.diag(gram)
    require((scale > 0).all() and np.isfinite(rhs).all() and ridge >= 0, 'Unidentified features')
    return np.linalg.solve(gram + ridge*np.diag(scale), rhs)


def regress(games):
    return np.stack([fit(games, whole) for whole in (False, True)])


def credits(phi, a, coeff):
    moved = np.stack([a, a+correction(phi[:, 1]), *(a-coeff @ phi.T)])
    return moved.astype(np.float32).astype(float)


def vector_check(lanes):
    """Fit on one lane's games only and evaluate the other, then reverse."""
    require(set(lanes[0]).isdisjoint(lanes[1]), 'Overlapping registration indices')
    result = []
    for j in (0, 1):
        coeff = regress(lanes[1-j].values())
        vectors = np.array([credits(phi, a, coeff) @ x for phi, a, x in lanes[j].values()])
        result.append(vectors - vectors.mean(0))
    energies = np.stack([(r*r).sum((0, 2)) for r in result])
    return dict(lanes=(energies/energies[:, :1]).tolist(),
                pooled=(energies.sum(0)/energies[:, 0].sum()).tolist())


def projection(rows, side, coeff):
    """A fixed direction from the other learner. Never use the update fit on this game."""
    active = rows[(rows[:, 1] == side) & (rows[:, 2] > 1)]
    require(len(active) and (active[:, 4] == active[0, 4]).all() and active[0, 4] in (-1, 1)
            and np.isfinite(active).all(), 'Invalid trajectory')
    v, z = active[:, 5], active[0, 4]
    phi = features(v, active[:, 2])
    old = advantage(v, z).astype(np.float32).astype(float)
    a = credits(phi, old, coeff)
    center = active[:, 8]
    ratio = np.exp(center-active[:, 13])
    clipped = np.minimum(ratio*a, ratio.clip(.8, 1.2)*a)-a
    return np.array([np.full(len(a), len(v)), a @ center, clipped.sum(1), (a*old < 0).sum(1)])


def interval(v):
    return [float(v[0]), *np.quantile(v[1:], [.025, .975]).tolist()]


def summarize(lanes, draws=DRAWS):
    """Pair registration indices across all four lanes. Recenter each lane in each draw."""
    n = lanes.shape[1]
    require(lanes.shape == (4, n, 4, len(MODES)) and n > 1 and np.isfinite(lanes).all(),
            'Incomplete projected games')
    w = np.empty((draws+1, n))
    w[0] = 1.
    w[1:] = np.random.default_rng(731).multinomial(n, np.full(n, 1/n), draws)
    count = w @ lanes[:, :, 0, 0].sum(0)
    variance = np.zeros((len(w), len(MODES)))
    ratios = []
    for x in lanes[:, :, 1]:
        energy = w @ (x*x) - (w @ x)**2/n
        variance += energy
        ratios.append((energy[0]/energy[0, 0]).tolist())
    require((variance > 0).all(), 'Degenerate sample')
    gains = [1000*(w @ lanes[:, :, k].sum(0))/count[:, None] for k in (1, 2)]
    flips = lanes[:, :, 3].sum((0, 1))/count[0]
    return dict(games=n*4, choices=int(count[0]), lane_ratios=ratios,
                methods={mode: dict(variance_pct=interval(100*(variance[:, i]/variance[:, 0]-1)),
                                   vs_lagged_pct=interval(100*(variance[:, i]/variance[:, 1]-1)),
                                   vs_row_pct=interval(100*(variance[:, i]/variance[:, 2]-1)),
                                   projection=interval(gains[0][:, i]),
                                   delta=interval(gains[0][:, i]-gains[0][:, 0]),
                                   clipped_delta=interval(gains[1][:, i]-gains[1][:, 0]),
                                   sign_change=flips[i]) for i, mode in enumerate(MODES)})


def run(root):
    captures = [direction.load(root/'delta-e547', j) for j in (0, 1)]
    held = np.ones(GAMES, dtype=bool)
    for d in captures:
        held[np.unique(d['game']).astype(int)] = False
    require(held.sum() == 322, 'Changed E547 registration groups')
    result = dict(names=NAMES, modes=MODES, draws=DRAWS, ridge=RIDGE, fit_games=108, held_indices=int(held.sum()))
    coeff = []
    for i, side in enumerate(SIDES):
        lanes = [training_games(d, i) for d in captures]
        check = vector_check(lanes)
        fitted = regress([row for lane in lanes for row in lane.values()])
        coeff.append(fitted)
        result[side] = dict(vector_check=check, coefficients=fitted.tolist())

    def measure(rows, side):
        if not held[int(rows[0, 0])]:
            return np.zeros((4, len(MODES)))
        return projection(rows, side, coeff[side])

    for name, jobs in [('E510', ORDERED), ('E516', SOURCES['cloud-curve-e398'])]:
        scores = load(root/'update-e510', jobs, measure=measure)
        for i, side in enumerate(SIDES):
            result[side][name] = summarize(scores[:, held, i])
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path('.neural'))
    print(json.dumps(run(parser.parse_args().root), allow_nan=False))
