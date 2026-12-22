"""E1373. Does an opening update point toward wins on other registrations?

From operator game/ run fork_direction.py with one BLAS thread, CUDA hidden.
Use the existing E1336 and E1337 archives. No new games or persisted models.
"""
from dataclasses import dataclass
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_allocation
import fork_control
from span_window import _bind


N, SEEDS, RMS = 430, 256, .1
HORIZONS = ('one', 'two', 'terminal')
TRAIN = np.flatnonzero(np.arange(N) % 3 != 0)
HELD = np.flatnonzero(np.arange(N) % 3 == 0)


@dataclass(frozen=True)
class Menu:
    p: np.ndarray
    x: np.ndarray
    a: int
    b: int
    u: float
    before: float
    values: np.ndarray  # suffix draw, branch, horizon


def menus(roots, z, values, *, direct):
    require(len(roots) == N and z.ndim == 2 and z.shape[1] == 192 and np.isfinite(z).all()
            and values.shape == (1 if direct else 5, N, 2, 3)
            and ((values >= 0) & (values <= 1)).all()
            and np.isin(values[..., -1], [0, 1]).all(), 'Wrong archive')
    offset, result = 0, []
    for i, root in enumerate(roots):
        if not root:
            result.append(None)
            continue
        a, b = root['actions']
        p, u, v = fork_control.proposal(np.asarray(root['scores']), [a, b])
        features = z[offset:offset+len(p)]
        offset += len(p)
        require(len(features) == len(p) and -1 <= root['value'] <= 1, 'Missing readouts')
        x = features-p@features
        result.append(Menu(p, x, a, b, v if direct else u, (root['value']+1)/2, values[:, i]))
    require(offset == len(z), 'Unexpected readouts')
    return result


def ascent(folder):
    # Keep the E1337 proof and opening audit, including the exact proposal.
    s = fork_allocation.direct
    observed = _bind(s.audit.observed, LABEL=s.study.LABEL, proposal=s.study.proposal,
                     target=_bind(s.base.target, LABEL=s.study.LABEL))
    for slot, pin in enumerate(fork_allocation.PINS):
        roots, z, arms = s.verify(folder, slot, pin)
        pairs = [observed(r, i, slot, arms) for i, r in enumerate(roots)]
        scores = s.values(roots, np.array([p[0] for p in pairs]))
        yield menus(roots, z, scores[None], direct=True)


def sustain(folder):
    paired = fork_control.paired
    index, slot, active, _, values, _, _ = paired.load(folder, fork_control.draws.PINS)
    for j in range(4):
        path, pins, roots = paired.visible.source(folder, j)
        raw = paired.visible.checked(path/'features.npy', pins['features.npy'])
        z = np.load(BytesIO(raw), allow_pickle=False).astype(float)
        require(np.array_equal(index[slot == j], np.arange(N))
                and np.array_equal(active[slot == j], list(map(bool, roots))), 'Unmatched menu order')
        yield menus(roots, z, values[:, slot == j], direct=False)


def terms(m):
    """One live stratum vs both. Correct B once for the actual recorded proposal."""
    a, b = m.a, m.b
    mass = m.p[a]
    # Sum others directly even for near-deterministic menus.
    rest = m.p[np.arange(len(m.p)) != a].sum()
    require(0 < mass < 1 and rest > 0 and 0 < m.u <= 1, 'Missing proposal')
    y = m.values-m.before
    first = y[:, 0, :, None]*m.x[a]
    other = y[:, 1, :, None]*m.x[b]*(m.p[b]/rest/m.u)
    return first, other, mass


def direction(train, rng):
    """One fit per learner, suffix replica and horizon. No scoring rows."""
    rows = [m for m in train if m is not None]
    require(len(rows) > 0, 'No training openings')
    a, b, p = (np.stack(col) for col in zip(*(terms(m) for m in rows), strict=True))
    draws, horizons, width = a.shape[1:]
    # Same synthetic stratum allocation for all horizons of a given draw.
    choose = rng.random((draws, SEEDS, len(rows))) < p
    weight = np.concatenate((np.broadcast_to(p, (draws, 1, len(p))), choose), axis=1)
    delta = (a-b).transpose(1, 0, 2, 3).reshape(draws, len(rows), -1)
    updates = weight @ delta + b.sum(axis=0).reshape(draws, 1, -1)
    updates = updates.reshape(draws, SEEDS+1, horizons, width)
    z = np.concatenate([m.x*np.sqrt(m.p[:, None]) for m in rows])
    fisher = (z.T @ z)/len(rows)
    flat = updates.reshape(-1, width)
    square = np.einsum('ij,ij->i', flat@fisher, flat)
    require((square > 0).all() and np.isfinite(square).all(), 'Degenerate update')
    return (flat*(RMS/np.sqrt(square))[:, None]).reshape(updates.shape)


def gains(m, moves):
    """First-click probability transfer, retaining the original policy thereafter."""
    logits = moves @ m.x.T + np.log(m.p)
    q = np.exp(logits-logits.max(axis=1, keepdims=True))
    q /= q.sum(axis=1, keepdims=True)
    ratio = (q[:, m.b]-m.p[m.b])/m.u
    # At a scoring registration average all its separate continuation draws.
    gap = (m.values[:, 1, -1]-m.values[:, 0, -1]).mean()
    return ratio*gap, abs(q-m.p).sum(1)/2, abs(ratio)


def evaluate(rows, slot, seed):
    require(len(rows) == N, 'Missing deals')
    train = [rows[i] for i in TRAIN]
    updates = direction(train, np.random.default_rng([1373, seed, slot]))
    count, n, horizons, width = updates.shape
    flat = updates.reshape(-1, width)
    result = np.zeros((len(HELD), n, horizons, 2))
    peak = 0.
    for j, i in enumerate(HELD):
        if rows[i] is None:
            continue
        value, moved, ratio = gains(rows[i], flat)
        peak = max(peak, float(ratio.max()))
        result[j] = np.stack((value, moved), axis=-1).reshape(count, n, horizons, 2).mean(0)
    require(np.isfinite(result).all() and np.isfinite(peak), 'Invalid transfer')
    return result, peak, [sum(rows[i] is not None for i in ix) for ix in (TRAIN, HELD)]


def summary(rows, seed):
    studies = [evaluate(r, slot, seed) for slot, r in enumerate(rows)]
    require(len(studies) == 4, 'Expected four independent readouts')
    # Slots, held registrations, allocation, horizon, gain or probability moved.
    data = 100*np.stack([s[0] for s in studies])
    peak = max(s[1] for s in studies)
    active = np.sum([s[2] for s in studies], axis=0)
    n = len(HELD)
    weights = np.random.default_rng(1373).multinomial(n, np.full(n, 1/n), 10000)

    def estimate(x):
        require(x.shape == (4, n), 'Unmatched scores')
        points = x.mean(0)
        interval = np.quantile(weights@points/n, [.025, .975])
        loo = (points.sum()-points)/(n-1)
        return dict(pp=float(points.mean()), paired95=interval.tolist(), learners=x.mean(1).tolist(),
                    omit=[float(loo.min()), float(loo.max())])

    paired, single = data[:, :, 0], data[:, :, 1:].mean(2)
    scores = {}
    for i, name in enumerate(HORIZONS):
        p, s = paired[:, :, i, 0], single[:, :, i, 0]
        scores[name] = dict(paired=estimate(p), single=estimate(s), difference=estimate(p-s),
                            moved=[float(t[:, :, i, 1].mean()) for t in (paired, single)],
                            draw_sd=float(data[:, :, 1:, i, 0].mean((0, 1)).std(ddof=1)))
    scores['two_minus_one'] = estimate(paired[:, :, 1, 0]-paired[:, :, 0, 0])
    return dict(active=active.tolist(), max_weight=peak, scores=scores)


def report(folder):
    return dict(ascent=summary(ascent(folder), 0), sustain=summary(sustain(folder), 1))


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve(strict=True)), sort_keys=True, allow_nan=False))
