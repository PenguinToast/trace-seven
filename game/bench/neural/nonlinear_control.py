"""E801. Estimate the effect of a nonlinear, action-dependent PPO control variate.

Run from game/ on CPU with one BLAS thread. Use only E588's pinned training
tables. The score x is for a zero additive linear logit at the input to
the frozen policy head, as in E752. It is not the entire network gradient.
"""
import json
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from menu_gradient import PINS, reply
from paired_credit import advantage


SEED, FOLDS, DRAWS = 801, 6, 4000


def split(groups, k):
    """Hold out complete registrations, across both roles and all four jobs."""
    test, cal = groups == k, groups == (k+1) % FOLDS
    return ~(test | cal), cal, test


def assignments():
    rng = np.random.default_rng(SEED)
    keys = np.concatenate([reply.games(i) for i in range(2)])
    require(len(np.unique(keys)) == len(keys) == 108, 'Changed registration split')
    # E588 uses one auxiliary draw stream per lane, reset across jobs.
    # Alternate the lanes so scoring and calibration never reuse this stream.
    folds = np.concatenate([i + 2*(rng.permutation(len(reply.games(i))) % (FOLDS//2))
                            for i in range(2)])
    return keys, folds


def cohort(tables, seat, keys):
    """Sort only within a seat. Neither labels nor future decisions enter x or c."""
    rows = {key: [] for key in ('context', 'chosen', 'draw', 'credit')}
    lengths = []
    for lanes in tables:
        groups = []
        for data in lanes:
            ids = np.flatnonzero(data['seat'] == seat)
            ids = ids[np.argsort(data['game'][ids], kind='stable')]
            group, counts = np.unique(data['game'][ids], return_counts=True)
            require((data['count'][ids] > 1).all(), 'Unexpected forced row')
            groups.extend(group)
            lengths.extend(counts)
            for k in ('context', 'chosen', 'draw'):
                rows[k].append(data[k][ids])
            for ix in np.split(ids, counts.cumsum()[:-1]):
                z = data['z'][ix]
                require(z[0] in (-1, 1) and (z == z[0]).all(), 'Mixed results in one game')
                rows['credit'].append(advantage(data['v'][ix].astype(float), z[0]))
        require(np.array_equal(groups, keys), 'Registration order changed')
    return {k: np.concatenate(v) for k, v in rows.items()}, np.asarray(lengths)


def predict(rows, train, seed):
    """Fit on sampled actions alone. Score each held-out choice and its other draw."""
    x = torch.as_tensor(rows['chosen'], dtype=torch.float32)
    alt = torch.as_tensor(rows['draw'], dtype=torch.float32)
    c = torch.as_tensor(rows['context'], dtype=torch.float32)
    y = torch.as_tensor(rows['credit'][train], dtype=torch.float32)
    w = x.shape[1]
    # Same damping rule as E628, but here x comes from before the policy head.
    gram = x[train].T @ x[train]
    beta = torch.linalg.solve(gram + torch.eye(w)*(gram.trace()/w), x[train].T @ y)
    hold = ~train
    linear = tuple((v[hold] @ beta).numpy() for v in (x, alt))

    c = c - c[train].mean(0)
    c = c / c[train].square().mean().sqrt().clamp_min(1.e-6)
    scale = x[train].square().mean().sqrt().clamp_min(1.e-6)
    x, alt = x/scale, alt/scale
    torch.manual_seed(seed)
    move = nn.Linear(w, 32, bias=False)
    state = nn.Linear(w, 32)
    head = nn.Linear(32, 1, bias=False)
    nn.init.zeros_(head.weight)
    opt = torch.optim.AdamW([*move.parameters(), *state.parameters(), *head.parameters()], lr=.003)

    def q(a, context):
        return head(move(a).tanh() * state(context).tanh()).squeeze(1)

    a, context = x[train], c[train]
    for _ in range(3):
        for idx in torch.randperm(len(y)).split(512):
            opt.zero_grad(set_to_none=True)
            loss = (q(a[idx], context[idx]) - y[idx]).square().mean()
            loss.backward()
            opt.step()
    with torch.no_grad():
        nonlinear = tuple(q(v[hold], c[hold]).numpy() for v in (x, alt))
    return {'linear': linear, 'nonlinear': nonlinear}


def moments(lengths, x, draw, credit, picked, other):
    """Estimate complete-game energy of the *exact* legal-sum correction.

    Set f=x*q, G=sum(x*A), and D=sum(f-E[f|menu]). The additional draw
    is independent of the actual continuation, so E[G.D] is unchanged
    by replacing E[f|menu] with f(draw). Under on-policy sampling, terms
    in D have zero conditional means and no cross-time covariance. Hence
    E[||D||²] = E[sum ||f(chosen)-f(draw)||² / 2]. Simply squaring the
    sampled game correction would charge the extra draw's noise as well.
    """
    require(lengths.min() > 0 and lengths.sum() == len(credit) == len(x)
            and x.shape == draw.shape and credit.shape == picked.shape == other.shape,
            'Missing games or scores')
    starts = np.r_[0, lengths.cumsum()[:-1]]

    def total(v):
        return np.add.reduceat(v, starts, axis=0)

    def dot(a, b):
        return np.einsum('ij,ij->i', a, b)

    g = total(x*credit[:, None])
    delta = x*picked.astype(float)[:, None] - draw*other.astype(float)[:, None]
    sampled = total(delta)
    return np.column_stack([dot(g, g), dot(g, sampled), total(dot(delta, delta))*.5,
                            total(credit**2), total((credit-picked)**2)])


def score(rows, lengths, folds):
    groups = np.tile(folds, len(PINS))
    output = {arm: np.zeros((len(groups), 5)) for arm in ('linear', 'nonlinear')}
    weights = {arm: [] for arm in output}
    for k in range(FOLDS):
        train, cal, test = split(groups, k)
        inside = np.repeat(train, lengths)
        estimates = predict(rows, inside, SEED+k)
        for arm, pred in estimates.items():
            m = moments(lengths[~train], rows['chosen'][~inside], rows['draw'][~inside],
                        rows['credit'][~inside], *pred)
            _, cross, square, *_ = m[cal[~train]].sum(0)
            alpha = np.clip(cross/square, 0., 1.) if square else 0.
            weights[arm].append(float(alpha))
            base, cross, square, null, error = m[test[~train]].T
            output[arm][test] = np.column_stack([base, square-2*cross,
                                                alpha**2*square-2*alpha*cross, null, error-null])
    return output, weights


def summarize(output, folds):
    """Pair complete registrations within each test fold conditional on the fits."""
    rng = np.random.default_rng(SEED)
    weights = np.ones((1+DRAWS, len(folds)))
    for k in range(FOLDS):
        ids = np.flatnonzero(folds == k)
        weights[1:, ids] = rng.multinomial(len(ids), np.full(len(ids), 1/len(ids)), size=DRAWS)
    result, changes = {}, {}

    def interval(values):
        return [values[0], *np.quantile(values[1:], [.025, .975])]

    for arm, rows in output.items():
        grouped = rows.reshape(len(PINS), len(folds), -1).sum(0)
        base, unit, tuned, null, error = (weights @ grouped).T
        require((base > 0).all() and (null > 0).all(), 'Degenerate score or credit')
        changes[arm] = 100*tuned/base
        result[arm] = dict(unit=interval(100*unit/base), calibrated=interval(changes[arm]),
                           mse=interval(100*error/null))
    result['calibrated_difference'] = interval(changes['nonlinear']-changes['linear'])
    return result


def report():
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    keys, folds = assignments()
    tables = [reply.read(job, reply.DEST/(job+'.npz'), pin)[0] for job, pin in PINS.items()]
    out = dict(pins=PINS, groups=len(keys), folds=FOLDS, games=len(keys)*len(tables),
               draws=DRAWS, seed=SEED, units='percent change and paired 95% limits')
    for seat, name in enumerate(reply.SIDES):
        rows, lengths = cohort(tables, seat, keys)
        estimates, weights = score(rows, lengths, folds)
        out[name] = dict(choices=int(lengths.sum()), alpha=weights, **summarize(estimates, folds))
    return out


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
