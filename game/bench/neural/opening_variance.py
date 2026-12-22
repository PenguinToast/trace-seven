"""E1299. How much of future Runner value distinguishes two opening moves?

CPU only. From operator game/ run python -IB PATH/opening_variance.py
with CUDA hidden and one BLAS thread. Uses E1238 / E1264 training tapes.
The paired continuations know the actual private world. These are offline
diagnostics, never policy inputs or a test of general playing strength.
"""
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import delayed_state
from plan_actions_score import Paired


HORIZONS = ('one', 'two', 'terminal')


def values(roots, wins):
    """E1238 used the first voluntary main at least k rounds later.
    One observation can serve both horizons. Use the win if none remains.
    """
    n = len(roots)
    require(wins.shape == (n, 2) and np.isin(wins, (0, 1)).all(), 'Wrong outcomes')
    x = np.repeat(wins.astype(float)[..., None], 3, axis=2)
    before = np.zeros(n)
    for i, root in enumerate(roots):
        if root is None:
            require(wins[i, 0] == wins[i, 1], 'Divergence without a fork')
            continue
        before[i] = (1 + root['value']) / 2
        require(0 <= before[i] <= 1 and len(root['future']) == 2, 'Invalid opening')
        for arm, later in enumerate(root['future']):
            require(len(later) <= 2 and all(-1 <= v <= 1 for v in later), 'Invalid forecast')
            x[i, arm, :len(later)] = [(1+v)/2 for v in later]
    return before, x


def cross(x, y):
    """Mean of six ordered products across distinct continuation draws."""
    require(x.shape == y.shape and x.ndim == 2 and x.shape[1] == 3, 'Expected three draws')
    return (x.sum(1)*y.sum(1) - (x*y).sum(1))/6


def components(x, y, before, groups, draws):
    """Use equal arm weights. m and d are the common level and signed
    half-gap. Conditional on a fixed opening, products on distinct draws
    estimate squares of the expected level and gap without rollout noise.
    Within a draw A and B may be correlated. Never square a draw average
    to estimate the action component or clip noisy estimates to zero.
    """
    require(x.shape == y.shape == (len(groups), 3, 2) and before.shape == groups.shape
            and np.isin(y, (0, 1)).all() and np.isfinite(x).all(), 'Invalid continuations')
    m = x.mean(2)
    d = (x[:, :, 0]-x[:, :, 1])/2
    gap = y[:, :, 0]-y[:, :, 1]
    # The same resampled registrations enter each moment and denominator.
    # Rows are eligible openings. Position 0 is the original estimate.
    def aggregate(z):
        return np.bincount(groups, weights=z, minlength=draws.shape[1])

    n = draws @ aggregate(np.ones(len(groups)))
    require((n > 0).all(), 'No openings in resample')

    def mean(z):
        return np.r_[z.mean(), (draws @ aggregate(z))/n]

    center = mean(m.mean(1))**2
    total = mean((x*x).mean((1, 2))) - center
    shared = mean(cross(m, m)) - center
    action = mean(cross(d, d))
    noise = total - shared - action
    # Score a single draw against each *other* draw's terminal win.
    # For raw levels compare with the original pre-action critic. For
    # A-minus-B gaps compare with predicting no difference between moves.
    ybar = y.mean((1, 2))
    raw_gain = before**2 - 2*before*ybar - (x*x).mean((1, 2))
    for arm in range(2):
        raw_gain += cross(x[:, :, arm], y[:, :, arm])
    contrast_gain = 2*cross(2*d, gap) - (4*d*d).mean(1)

    def estimate(v):
        return dict(mean=float(v[0]), interval95=np.quantile(v[1:], [.025, .975]).tolist())

    parts = dict(shared=shared, action=action, noise=noise)
    require((total > 0).all(), 'Undefined variance shares')
    return dict(total=estimate(total), variance={k: estimate(v) for k, v in parts.items()},
                fraction={k: estimate(v/total) for k, v in parts.items()},
                brier_gain_vs_before=estimate(mean(raw_gain)),
                gap_mse_gain_vs_zero=estimate(mean(contrast_gain)))


def sample(folder, slot):
    import opening_pairs

    sources = list(delayed_state.sources(folder, slot))
    require(len(sources) == 3, 'Missing continuations')
    before, x = map(np.stack, zip(*(values(roots, delayed_state.outcomes(arms))
                                     for _, _, roots, arms, _ in sources), strict=True))
    require((np.ptp(before, axis=0) < 2e-7).all(), 'Changed pre-action forecast')
    targets = np.array([opening_pairs.target(slot, i) for i in range(len(before[0]))])
    return sources[0][-1]['active'], before[0], x.transpose(1, 0, 2, 3), targets


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Offline only')
    active, before, x, targets = map(np.concatenate, zip(*(sample(folder, s) for s in range(4)), strict=True))
    index, slots = np.tile(np.arange(430), 4), np.repeat(np.arange(4), 430)
    held = index % 3 == 0
    pair = Paired(index[held], slots[held])
    active, before, x, targets = (v[held] for v in (active, before, x, targets))
    require(active.sum() == 557 and x.shape == (576, 3, 2, 3), 'Changed held grid')
    y = x[..., -1]
    gap = y[:, :, 0]-y[:, :, 1]

    def summary(assigned):
        keep = active & assigned
        results = {}
        for j, name in enumerate(HORIZONS):
            forecast = x[..., j]
            results[name] = components(forecast[keep], y[keep], before[keep], pair.groups[keep], pair.draws)
        return dict(scheduled=int(assigned.sum()), eligible=int(keep.sum()), **results)

    # Scoring switches on all scheduled openings keeps misses and ties
    # at A. Average across draw pairs before the registration bootstrap.
    play = {}
    for j, name in enumerate(HORIZONS):
        choose_b = x[:, :, 1, j] > x[:, :, 0, j]
        play[name] = dict(switches=int(choose_b.sum()),
                          vs_a_pp=pair.estimate(-100*cross(choose_b.astype(float), gap), np.ones_like(active)))
    return dict(registered=144, draws=3, favorite=int(y[..., 0].sum()), alternative=int(y[..., 1].sum()),
                play=play, all=summary(np.ones_like(active)), early=summary(targets <= 4),
                late=summary(targets >= 5))


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), sort_keys=True, allow_nan=False))
