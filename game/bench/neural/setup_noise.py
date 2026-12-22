"""E1427. Noise removed from earlier Runner main choices by an E1337 fork.

Run setup_noise.py from operator game/ with CPU Torch and one BLAS thread.
All endpoints and baselines are signed Runner values. One and two are
measured from the fork, with terminal fallback. This measures a hypothetical
endpoint residual, not the current GAE trace, a gradient or playing strength.
Use --terminal-control to adjust a live terminal residual with paired forecasts.
"""
from argparse import ArgumentParser
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from fork_allocation import LANES, PINS, direct
from span_window import _bind


def mass(root):
    # In E1337 A is always the favorite. B is drawn directly from the
    # conditional complement. Its stratum represents every other action.
    p, _, v = direct.control.proposal(np.asarray(root['scores']), root['actions'])
    a, b = root['actions']
    q = p[a]
    require(0 < q < 1 and np.isclose(p[b]/v, 1-q, rtol=1e-10, atol=1e-15), 'Wrong fork mass')
    return q


def previous(game, target, root):
    """Match the first qualifying voluntary menu against the ordinary E1279 run."""
    mains = game[game[:, 2] == direct.opening_delay.MAIN]
    eligible = mains[mains[:, 1] >= target]
    require(bool(len(eligible)) == (root is not None), 'Different fork coverage')
    if root is None:
        return np.empty(0)
    step, turn, _, value = eligible[0, :4]
    # E1279 counts Runner rows only, E1337 ticks count both seats.
    require(turn == root['turn'] and step <= root['tick'] and
            abs(float(value)-root['value']) < 1e-6, 'Different fork clock or forecast')
    before = mains[mains[:, 1] == turn-1, 3].astype(float)
    require(len(before) > 0, 'Missing previous turn')
    return before


def moments(q, scores, baselines):
    """One scheduled game. Absolute variance saved once, then sums across rows."""
    require(0 < q < 1 and scores.shape == (2, 3) and baselines.ndim == 1 and len(baselines)
            and (np.abs(scores) <= 1).all() and (np.abs(baselines) <= 1).all(), 'Invalid signed labels')
    a, b = scores
    x, y = a-baselines[:, None], b-baselines[:, None]
    single = q*x**2+(1-q)*y**2
    mixed = (q*x+(1-q)*y)**2
    # The policy draw between strata is integrated out. Noise within
    # the two continuations (including which B was drawn) remains.
    saved = q*(1-q)*(a-b)**2
    require(np.allclose(single-mixed, saved, atol=1e-13, rtol=1e-12), 'Conditional moment mismatch')
    return np.column_stack((np.ones(3), np.full(3, len(x)), saved, single.sum(0), mixed.sum(0)))


def sample(folder, slot, pin):
    roots, _, arms = direct.verify(folder, slot, pin)
    target = _bind(direct.base.target, LABEL=direct.study.LABEL)
    observed = _bind(direct.audit.observed, LABEL=direct.study.LABEL,
                     proposal=direct.study.proposal, target=target)
    pairs = [observed(root, i, slot, arms) for i, root in enumerate(roots)]
    signed = 2*direct.values(roots, np.asarray([w for w, _ in pairs]))-1
    raw = direct.audit.checked(folder/f'opening-credit-e1279-{slot}.npz', direct.opening_delay.PINS[slot])
    with np.load(BytesIO(raw), allow_pickle=False) as db:
        data, lengths = db['data'], db['lengths']
    require(len(lengths) == direct.N and lengths.sum() == len(data), 'Incomplete Runner histories')
    games = np.split(data, lengths.cumsum()[:-1])
    # No fork means zero saved variance for this scheduled game. There
    # is no earlier residual to include in the row-weighted comparison.
    rows = np.zeros((direct.N, 3, 5))
    gaps = np.zeros((direct.N, 3))
    for i, (game, root) in enumerate(zip(games, roots, strict=True)):
        before = previous(game, target(slot, i), root)
        if root is not None:
            q = mass(root)
            direct.costs(root, [len(a['trace'][i]) for a in arms], q)
            rows[i] = moments(q, signed[i], before)
            gaps[i] = np.sqrt(len(before)*q*(1-q))*(signed[i, 0]-signed[i, 1])
    return rows, gaps


def summarize(rows, draws=10000, names=direct.audit.NAMES):
    """Resample registrations in lockstep across learners, horizons and both estimators."""
    lanes, n, _, _ = rows.shape
    counts = np.random.default_rng(1427).multinomial(n, np.full(n, 1/n), draws)
    pooled = rows.sum(axis=0).reshape(n, -1)
    totals = np.vstack((pooled.sum(0), counts @ pooled)).reshape(-1, 3, 5)
    per_lane = rows.sum(axis=1)
    out = dict(registrations=n, scheduled=n*lanes, forks=int(totals[0, 0, 0]),
               previous_mains=int(totals[0, 0, 1]), by_lane={
                   label: dict(forks=int(t[0, 0]), previous_mains=int(t[0, 1]))
                   for label, t in zip(LANES, per_lane, strict=True)})

    def metric(x):
        return dict(estimate=float(x[0]), ci95=np.quantile(x[1:-lanes], [.025, .975]).tolist(),
                    by_lane=x[-lanes:].tolist())

    # The point estimate pools moments before division. Zero-fork games
    # still count in the scheduled denominator of each bootstrap draw.
    games = np.r_[np.full(len(totals), n*lanes), np.full(lanes, n)]
    together = np.concatenate((totals, per_lane))
    for j, name in enumerate(names):
        _, count, saved, single, mixed = together[:, j].T
        require((count > 0).all() and (single > 0).all(), 'Missing predecessor evidence')
        out[name] = dict(saved_per_game=metric(saved/games),
                         single_per_row=metric(single/count), mixed_per_row=metric(mixed/count),
                         saved_per_row=metric((single-mixed)/count),
                         fraction_of_single=metric((single-mixed)/single))
    return out


def control(gaps, held, columns):
    """Fit a common, no-intercept control on other registrations.

    For live stratum I subtract beta @ (forecast_I - mixed_forecast)
    from its terminal residual. This has zero conditional mean. The
    remaining gap is delta_terminal - beta @ delta_forecast. Each
    input gap includes sqrt(n_previous * q * (1-q)).
    """
    x, y = gaps[:, :, columns], gaps[:, :, 2]
    design = x[:, ~held].reshape(-1, len(columns))
    beta, _, rank, _ = np.linalg.lstsq(design, y[:, ~held].ravel(), rcond=None)
    require(rank == len(columns), 'Degenerate control fit')
    saved = y[:, held]**2-(y[:, held]-x[:, held]@beta)**2
    return beta, saved


def terminal_control(rows, gaps, held):
    """The same live terminal objective for every comparison. No refit on held draws."""
    names = ('one', 'two', 'both')
    fits = {}
    base = rows[:, held, 2]
    require(np.allclose(base[:, :, 3]-base[:, :, 4], gaps[:, held, 2]**2),
            'Wrong terminal difference')
    adjusted = np.repeat(base[:, :, None, :], 3, axis=2)
    for j, cols in enumerate(((0,), (1,), (0, 1))):
        beta, saved = control(gaps, held, cols)
        fits[names[j]] = beta.tolist()
        # Saved is summed over the predecessor rows. Keep zero for no fork.
        adjusted[:, :, j, 2] = saved/np.maximum(base[:, :, 1], 1)
        adjusted[:, :, j, 4] = base[:, :, 3]-saved
    return dict(lanes=LANES, fit_registrations=int((~held).sum()), coefficients=fits,
                held=summarize(adjusted, names=names), full_terminal=summarize(rows[:, held])['terminal'])


def report(folder, *, use_control=False):
    rows, gaps = zip(*(sample(folder, slot, pin) for slot, pin in enumerate(PINS)), strict=True)
    data = np.stack(rows)
    held = np.arange(direct.N) % 3 == 0
    if use_control:
        return terminal_control(data, np.stack(gaps), held)
    return dict(lanes=LANES, all=summarize(data), held=summarize(data[:, held]))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--terminal-control', action='store_true')
    result = report(Path('.neural').resolve(), use_control=cli.parse_args().terminal_control)
    print(json.dumps(result, allow_nan=False, sort_keys=True))
