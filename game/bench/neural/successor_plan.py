"""E1438. Plan better future choices in the E1436 fitted transition model.

Run successor_plan.py from operator game/ using the E1436 environment.
No hidden state, future menus or branch outcomes are available to the
deployed score. Every backup uses fitting registrations only.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import successor_credit as base
import successor_plan_score as windows


def soft_gain(scores, p, start, price):
    """Optimal expected centered value less price times KL to the actor.

    Ragged menus, one column per remaining horizon. An interval with zero
    probability is excluded even if its forecast is the largest.
    """
    require(scores.ndim == 2 and p.shape == scores.shape[:1] and len(start) and start[0] == 0
            and np.all(np.diff(start) > 0) and start[-1] < len(p) and np.isfinite(scores).all()
            and np.isfinite(price) and price > 0 and (p >= 0).all()
            and np.allclose(np.add.reduceat(p, start), 1., rtol=0, atol=1e-12), 'Invalid plan')
    high = np.maximum.reduceat(np.where(p[:, None] > 0, scores, -np.inf), start, axis=0)
    largest = np.repeat(high, np.diff(np.r_[start, len(p)]), axis=0)
    shift = np.minimum(0, scores-largest)
    total = np.add.reduceat(p[:, None]*np.exp(shift/price), start, axis=0)
    return high+price*np.log(total)-np.add.reduceat(p[:, None]*scores, start, axis=0)


def continuation(gain, jump):
    """Eligibility is determined by the transition after the original choice."""
    require(gain.shape == (len(jump), 2) and jump[-1] == -1, 'Open final history')
    out = np.zeros_like(gain)
    same, new = np.flatnonzero(jump == 0), np.flatnonzero(jump == 1)
    out[same] = gain[same+1]
    out[new, 1] = gain[new+1, 0]
    return out


def plan(immediate, same, advance, project, jump, options, p, start, price, depth):
    """Fitted Bellman iteration. Keep the transition fit and immediate reward fixed.

    Analytically integrate the original policy. Project only the extra
    regularized value of choosing a better response at each next menu.
    """
    k = same.shape[1]
    require(len(immediate) == k+options.shape[1] and depth > 0, 'Wrong transition dimensions')
    w = np.column_stack((immediate, immediate))
    for _ in range(1, depth):
        gain = soft_gain(options@w[k:], p, start, price)
        future = same@w[:k]+project@continuation(gain, jump)
        future[:, 1] += advance@w[:k, 0]
        w = immediate[:, None]+future
    require(np.isfinite(w).all(), 'Diverging rollout')
    return w


def fit(data, slot, held):
    rows, context, action, cov = base.training(data, slot, held)
    delta, jump, _, _, _ = base.edges(data['game'][rows], data['turn'][rows], data['terminal'][rows])
    x, sd, design, gram = base.basis(context, action)
    project = np.linalg.solve(gram, design.T)
    d = project@delta
    successors = []
    for kind in (0, 1):
        group = np.flatnonzero(jump == kind)
        successors.append(project[:, group]@x[group+1])
    same, advance = successors
    n = data['n'][rows]
    start = np.r_[0, n.cumsum()[:-1]]
    offsets = np.r_[0, data['n'].cumsum()]
    indices = np.arange(n.sum())+np.repeat(offsets[rows]-start, n)
    p = data['p'][indices].astype(float)
    # soft_gain centers option values inside each legal menu.
    actions = data['z'][indices].astype(float)/sd
    k = x.shape[1]
    current = base.compose(d, same, advance)
    # Fix the price at twice the RMS immediate preference over fit menus,
    # independent of any held return. Compare all final scores at .1 RMS.
    now = d[k:]/sd
    price = 2*np.sqrt(now@cov@now/len(rows))
    planned = plan(d, same, advance, project, jump, actions, p, start, price, base.BACKUPS)
    both = np.column_stack((current[k:], planned[k:]))/sd[:, None]
    gram_scores = both.T@cov@both/len(rows)
    scale = np.sqrt(gram_scores.diagonal())
    require((scale > 0).all() and np.isfinite(scale).all(), 'Invalid score RMS')
    corr = gram_scores/scale[:, None]/scale
    info = dict(price=float(price), rms=scale.tolist(), future_cos=float(corr[2, 3]),
                behavior_cos=float(corr[0, 1]), planning_cos=[float(corr[0, 2]), float(corr[1, 3])])
    directions = dict(zip(('model1', 'model2', 'soft1', 'soft2'), (.1*both/scale).T, strict=True))
    return directions, info


def at_price(directions, info):
    """E1441. Restore the log likelihood tilt Q/price for each horizon."""
    names = ('model1', 'model2', 'soft1', 'soft2')
    price = info['price']
    require(price > 0 and np.isfinite(price) and set(directions) == set(names), 'Invalid price or plan')
    return {name: directions[name]*(rms/(.1*price))
            for name, rms in zip(names, info['rms'], strict=True)}


def report(folder, *, priced=False):
    data = base.inputs(folder)
    reports = []
    for held in range(3):
        slots, info = zip(*(fit(data, slot, held) for slot in range(4)), strict=True)
        # Numerical cross-check against E1436's independent normal equations.
        for slot in range(4):
            original, _ = base.fit(data, slot, held)
            for h in ('model1', 'model2'):
                require(np.allclose(original[h], slots[slot][h], atol=1e-9, rtol=1e-9),
                        'Different frozen-policy solution')
        if priced:
            slots = [at_price(d, i) for d, i in zip(slots, info, strict=True)]
        reports.append(dict(fits=info, window=windows.measure(data, slots, held=held)))
    return reports


if __name__ == '__main__':
    from argparse import ArgumentParser
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--at-price', action='store_true', help='apply the same KL price used in the backups')
    print(json.dumps(report(Path('.neural').resolve(strict=True), priced=cli.parse_args().at_price),
                     sort_keys=True, allow_nan=False))
