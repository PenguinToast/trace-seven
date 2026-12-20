"""E662. Does the clipped policy objective transfer to independent self-play?

From game/ run python -IB bench/neural/actor_transfer.py .neural/update-e510
with one BLAS thread. Uses only the four pinned E510 and E516 score tables.
Positive gain means lower loss. No critic, mechanics or game-play claim.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from paired_credit import advantage
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load

SEED, DRAWS = 662, 4000
GRID = np.arange(11) / 10
N, LINEAR, RAW, CLIPPED, PENALTY, BONUS, FULL = range(7)


def game(rows, side):
    """Sum by whole game after assigning actor credit across all phases.

    Row zero scores the fitted direction. Remaining rows use the sibling
    direction at each probability-mixture fraction on the same histories.
    Full-menu KL is available only at the two child endpoints. A single
    sampled move on a larger menu cannot recover the full entropy.
    """
    seat = rows[rows[:, 1] == side]
    a = seat[seat[:, 2] > 1]
    require(len(a) and a[0, 4] in (-1, 1) and np.isfinite(seat).all()
            and np.all(seat[:, 4] == a[0, 4]) and np.all(np.abs(a[:, 5]) <= 1)
            and np.all(seat[:, 2] >= 1), 'Invalid seat history')
    adv = advantage(a[:, 5], a[0, 4]).astype(np.float32).astype(float)
    p, centered, kl = a[:, 6], a[:, 7:9].T, a[:, 12:14].T
    # E510 centered the selected log-ratio on the parent menu.
    delta = np.expm1(centered - kl)
    q = p * (1 + delta)
    require(np.all((0 < p) & (p < 1) & (0 < q) & (q < 1) & (kl >= -1e-12)), 'Invalid child policy')
    # Merging all unselected actions gives a lower bound. On two-option
    # menus it must recover the full divergence of each replayed child.
    merged = -p * (centered - kl) + (1-p) * (np.log1p(-p) - np.log1p(-q))
    binary = a[:, 2] == 2
    require(np.all(merged <= kl + 1e-11)
            and np.allclose(merged[:, binary], kl[:, binary], atol=1e-11, rtol=1e-8),
            'Inconsistent full-menu KL')

    # Subtract the identical parent surrogate A from each clipped term.
    # d = mixture_probability / behavior_probability - 1.
    d = np.vstack((delta[0], GRID[:, None] * delta[1]))
    raw = d * adv
    clipped = np.minimum(raw, np.clip(d, -.2, .2) * adv)
    log_ratio = np.log1p(d)
    sums = np.zeros((len(d), FULL+1))
    sums[:, N] = len(a)
    sums[[0, -1], LINEAR] = centered @ adv
    sums[:, RAW] = raw.sum(1)
    sums[:, CLIPPED] = clipped.sum(1)
    sums[:, PENALTY] = .2 * (d - log_ratio).sum(1)
    sums[[0, -1], FULL] = .2 * kl.sum(1)
    # Under an independent draw at p, log p - (q/p) log q estimates
    # H(q)-H(p). Never use this estimator for the fitted direction.
    sums[1:, BONUS] = .003 * (-d[1:] * np.log(p) - (1+d[1:]) * log_ratio[1:]).sum(1)
    return sums


def score(rows):
    """Sampled clipped objective with estimated entropy change, sibling only."""
    return rows[..., CLIPPED] - rows[..., PENALTY] + rows[..., BONUS]


def crossfit(fit, test):
    """Each draw refits on one cohort and scores the other, separately by seat."""
    require(fit.shape == test.shape and fit.ndim == 3 and fit.shape[1:] == (len(GRID), FULL+1)
            and np.all(fit[..., N] == fit[:, :1, N]) and np.all(test[..., N] == test[:, :1, N]),
            'Inconsistent cross-fit grids')
    best = score(fit).argmax(1)
    return GRID[best], test[np.arange(len(best)), best]


def interval(samples):
    return dict(mean=samples[0], paired95=np.quantile(samples[1:], [.025, .975]).tolist())


def summarize(own, sibling, selected):
    """Use voluntary choices as the denominator, including for paired contrasts."""
    scale = 1000 / own[:, N]
    require(np.all(own[:, N] == selected[:, N]) and np.all(sibling[..., N] == own[:, None, N]),
            'Changed decision population')
    full, half = sibling[:, -1], sibling[:, len(GRID)//2]

    def metric(values):
        return interval(scale * values)

    def endpoint(x):
        return dict(linear=metric(x[:, LINEAR]), raw=metric(x[:, RAW]), clipped=metric(x[:, CLIPPED]),
                    full_cost=metric(x[:, FULL]), sampled_cost=metric(x[:, PENALTY]),
                    clipped_minus_full=metric(x[:, CLIPPED] - x[:, FULL]),
                    clipped_minus_sampled=metric(x[:, CLIPPED] - x[:, PENALTY]))

    def estimate(x):
        return dict(clipped=metric(x[:, CLIPPED]), sampled_cost=metric(x[:, PENALTY]),
                    estimated_bonus=metric(x[:, BONUS]), estimated_gain=metric(score(x)))

    return dict(choices=int(own[0, N]), fitted=endpoint(own), sibling=endpoint(full),
                full=estimate(full), half=estimate(half), crossfit=estimate(selected),
                crossfit_minus_full=metric(score(selected) - score(full)),
                crossfit_minus_half=metric(score(selected) - score(half)),
                clipped_crossfit_minus_full=metric(selected[:, CLIPPED] - full[:, CLIPPED]))


def report(folder):
    cohorts = dict(E510=load(folder, ORDERED, measure=game),
                   E516=load(folder, SOURCES['cloud-curve-e398'], measure=game))
    require(all(a.shape == (4, GAMES, 2, len(GRID)+1, FULL+1) for a in cohorts.values()),
            'Expected two complete groups of sibling pairs')
    # Cluster the same 430 registration indices across all lanes, both
    # evaluation directions, both seats and both training cohorts.
    weights = np.random.default_rng(SEED).multinomial(GAMES, np.full(GAMES, 1/GAMES), size=DRAWS)
    weights = np.vstack((np.ones(GAMES), weights))
    out = {}
    for i, side in enumerate(SIDES):
        samples, selected = {}, {}
        for name, cohort in cohorts.items():
            total = cohort[:, :, i].sum(0)
            samples[name] = (weights @ total.reshape(GAMES, -1)).reshape(len(weights), *total.shape[1:])
        result = {}
        for fit, test in (('E510', 'E516'), ('E516', 'E510')):
            alpha, chosen = crossfit(samples[fit][:, 1:], samples[test][:, 1:])
            selected[test] = chosen
            lanes = cohorts[test][:, :, i, -1].sum(1)
            result[test] = dict(fit=fit, sibling_fraction=alpha[0],
                                sibling_minus_full_cost_by_lane=(1000 * (lanes[:, CLIPPED] - lanes[:, FULL])
                                                                 / lanes[:, N]).tolist(),
                                **summarize(samples[test][:, 0], samples[test][:, 1:], chosen))
        pooled = sum(samples.values())
        result['pooled'] = summarize(pooled[:, 0], pooled[:, 1:], sum(selected.values()))
        require(result['pooled']['choices'] == (343538, 843031)[i], 'Unexpected voluntary coverage')
        out[side] = result
    return dict(seed=SEED, draws=DRAWS, registration_indices=GAMES, fractions=GRID.tolist(), seats=out,
                note='Gains per 1,000 voluntary choices on frozen FP32 replays of BF16 actions. '
                     'Full cost uses .2 times full-menu KL. Sampled cost uses the PPO estimate. '
                     'Cross-fit maximizes the sampled clipped objective with estimated .003 entropy bonus. '
                     'Each fit and test share the registration grid but use different lanes. Intervals '
                     'condition on the fitted policies. No fresh-deck or playing strength inference.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.folder), allow_nan=False))
