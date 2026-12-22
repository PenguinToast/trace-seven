"""E1443. Which relative weaknesses recur on independent development shuffles?

Run deficit_transfer.py on CPU in the E1433 environment. Use the first
five courses to form scores, with no games against Hard. Reserve courses
6-10 for evaluation. Never use these scores to choose a training game.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from fork_precision import E1358, history, measured
from registration_support import GRID, digest
from turn_robust import families


def indicators(labels, n):
    _, groups, counts = np.unique(labels, return_inverse=True, return_counts=True)
    require(len(counts) == n and (counts == 144//n).all(), 'Unbalanced deck groups')
    return np.eye(n)[groups]


def design(keys):
    require(len(keys) == 144 and len({f for f, _ in keys}) == 144 and digest(keys) == GRID,
            'Expected the ordered E1030 registrations')
    family = [indicators([f[i] for f, _ in keys], 12) for i in (0, 1)]
    deck = [indicators([d[i] for _, (_, d) in keys], 24) for i in (0, 1)]
    require((family[0].T @ family[1] == 1).all() and
            all(np.isin(d.T @ f, [0, 6]).all() for d, f in zip(deck, family, strict=True)),
            'Expected two nested lists per family')
    x = np.column_stack(deck)
    u, singular, _ = np.linalg.svd(x, full_matrices=False)
    require((singular > 1e-8).sum() == 47, 'Disconnected list rotations')
    return family, deck, u[:, :47]


def split(gap, seat, basis):
    """Partition centered gap and include two overlapping sensitivity checks."""
    family, deck, u = basis
    own = ('corp', 'runner').index(seat)
    require(gap.shape == (144,) and np.isfinite(gap).all(), 'Invalid gap')
    x = gap - gap.mean()
    a, b = (m @ (m.T @ x / 12) for m in family)
    both = u @ (u.T @ x)
    parts = dict(own=(a, b)[own], opposing=(b, a)[own], variants=both-a-b, pairing=x-both)
    v = np.stack(list(parts.values()))
    require(np.allclose(v.sum(0), x) and np.allclose(v @ v.T, np.diag(np.diag(v @ v.T)), atol=1e-8),
            'Nonorthogonal components')
    # Physical list assignments are correlated across seats. Test each
    # list's unique contribution after removing the other side's list.
    for name, m in [('own_given_opposing', deck[1-own]), ('opposing_given_own', deck[own])]:
        parts[name] = both-m @ (m.T @ x / 6)
    return dict(all=x, **parts)


def gradients(x, y, weights):
    """Refit intercept and slope on each crossed family draw at the discovery scale."""
    require(x.shape == (144,) and y.shape[0] == 144 and np.isfinite(y).all()
            and weights.shape[1] == 144 and (weights >= 0).all()
            and np.allclose(weights.sum(1), 1) and x.std() > 1e-10, 'Invalid score or resampling grid')
    z = (x-x.mean())/x.std()
    mean = weights @ z
    var = weights @ (z*z) - mean**2
    require((var > 1e-10).all(), 'Degenerate family draw')
    w = weights * ((z[None, :] - mean[:, None])/var[:, None])
    return w @ y


def slopes(scores, outcomes, weights):
    """Outcomes in points per original SD, conditional on the fitted score."""
    x = np.asarray(scores, dtype=float)
    y = np.column_stack(list(outcomes.values()))
    sample = gradients(x, y, weights)
    z = (x-x.mean())/x.std()
    point = z @ y / len(z)
    bounds = np.quantile(sample, [.025, .975], axis=0)
    return dict(sd_pp=float(x.std()), estimates={
        name: [float(b), float(lo), float(hi)] for name, b, (lo, hi)
        in zip(outcomes, point, bounds.T, strict=True)})


def scores(table):
    """Two shared deals per course and registration, three ages, two siblings each."""
    require(table.shape == (10, 4, 3, 144, 2, 4) and np.isin(table, [0, 1]).all()
            and tuple(history.FINAL) == ('hard', 'medium', 'guarded', 'past'), 'Unexpected score layout')
    reference = table[..., 1, :]
    require((reference == reference[:, :, :1]).all() and (reference[:, ::2] == reference[:, 1::2]).all(),
            'Controls differ across learners or ages')
    ctrl = 100*reference[:, ::2, 0].mean(axis=1)
    player = 100*table[..., 0, :].mean(axis=(1, 2))
    # Positive when the learner trails the same-seat Hard control.
    gap = (ctrl[:5, :, 1:] - player[:5, :, 1:]).mean(axis=(0, 2))
    outcomes = {}
    for label in ('transfer', 'hard', 'medium', 'guarded', 'past'):
        ix = list(history.FIELDS[label])
        net = player[5:][:, :, ix].mean(axis=(0, 2))
        hard = ctrl[5:][:, :, ix].mean(axis=(0, 2))
        outcomes[label+'_gap'] = hard-net
        outcomes[label+'_net'] = net
        outcomes[label+'_control'] = hard
        # Within-course comparisons use identical shuffles at both ends.
        panel = table[5:, :, :, :, 0, :].astype(float)[..., ix]
        outcomes[label+'_mean_gain'] = 100*(panel[:, :, -1] - panel[:, :, 0]).mean(axis=(0, 1, 3))
    return gap, outcomes


def prepare():
    data, weights = measured()
    keys = sorted(families())
    basis = design(keys)
    result = {}
    for seat in history.SIDES:
        gap, outcomes = scores(data[seat])
        result[seat] = split(gap, seat, basis), outcomes
    return result, weights


def report(inputs, weights):
    result = {}
    for seat, (components, outcomes) in inputs.items():
        result[seat] = {k: slopes(x, outcomes, weights) for k, x in components.items()}
    return dict(source=E1358, grid=GRID, discovery=history.COURSES[:5],
                held=history.COURSES[5:], slopes=result)


if __name__ == '__main__':
    print(json.dumps(report(*prepare()), sort_keys=True, allow_nan=False))
