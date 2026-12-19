"""E561. How much noise does a one-action KL estimate add to two-option PPO?

Run python -B bench/neural/binary_noise.py .neural/update-e510 using NumPy.
The FP32 policy replays are diagnostic. No training or deal generation.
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


DIRECTIONS = ('own', 'sibling')
FRACTIONS = (.5, 1.)
# All gradients refer to the chosen logit. The other coordinate is its negative.
N, BINARY, SAMPLED, EXACT, NOISE, ACTUAL_DELTA, BEFORE, AFTER, FLIPS, FLIP_ENERGY, ROWS = range(11)


def penalty(p, q):
    """Selected-action gradient, exact gradient and conditional variance.

    Given binary probabilities p and q, the derivative with respect to the
    first logit is (q-p)*(1-q)/p if the first option was chosen, otherwise
    (q-p)*q/(1-p). Average over draws from p while holding q fixed.
    """
    require(np.all((0 < p) & (p < 1) & (0 < q) & (q < 1)), 'Expected interior binary probabilities')
    exact = .2 * (q-p)
    return exact*(1-q)/p, exact, exact**2*(1-p-q)**2/(p*(1-p))


def contributions(p, q, actor):
    sampled, exact, variance = penalty(p, q)
    ratio = q/p
    clipped = ((actor > 0) & (ratio > 1.2)) | ((actor < 0) & (ratio < .8))
    pg = np.where(clipped, 0., -actor * ratio * (1-q))
    entropy = .003*q*(1-q)*(np.log(q)-np.log1p(-q))
    old, new = pg+entropy+sampled, pg+entropy+exact
    flips = old*new < 0
    return np.array([np.sum(sampled**2), np.sum(exact**2), variance.sum(), np.sum((old-new)**2),
                     np.sum(old**2), np.sum(new**2), flips.sum(), np.sum(old[flips]**2)])


def game(rows, side):
    active = rows[(rows[:, 1] == side) & (rows[:, 2] > 1)]
    require(len(active) and active[0, 4] in (-1, 1) and np.all(active[:, 4] == active[0, 4])
            and np.all(np.abs(active[:, 5]) <= 1), 'Invalid ordinary game')
    # Credit still uses every voluntary decision, including larger menus.
    binary = active[:, 2] == 2
    actor = advantage(active[:, 5], active[0, 4]).astype(np.float32).astype(float)[binary]
    menus = active[binary]
    p = menus[:, 6]
    out = np.zeros((len(DIRECTIONS), len(FRACTIONS), ROWS))
    out[:, :, N], out[:, :, BINARY] = len(active), len(menus)
    if not len(menus):
        return out
    for i in range(len(DIRECTIONS)):
        kl = menus[:, 12+i]
        # Centered displacement is log(q/p) + KL(parent || child).
        log_ratio = menus[:, 7+i]-kl
        q = p*np.exp(log_ratio)
        require(np.all((p > 0) & (p < 1) & (q > 0) & (q < 1)), 'Invalid scored alternatives')
        other = np.log1p(-q)-np.log1p(-p)
        require(np.allclose(-p*log_ratio-(1-p)*other, kl, atol=1e-12, rtol=1e-8),
                'Mismatch against saved full-menu KL')
        for j, fraction in enumerate(FRACTIONS):
            # A halfway interpolation in logit space is a sensitivity check.
            r = (q if fraction == 1 else
                 1/(1+np.exp(np.log1p(-p)-np.log(p)+fraction*(other-log_ratio))))
            out[i, j, SAMPLED:] = contributions(p, r, actor)
    return out


def summarize(samples):
    n = samples[:, BINARY]
    before, after = samples[:, BEFORE], samples[:, AFTER]
    require(np.all((n > 0) & (samples[:, EXACT] > 0) & (before > 0)), 'Missing binary signal')

    def metric(x):
        return dict(value=x[0], paired95=np.quantile(x[1:], [.025, .975]).tolist())

    return dict(choices=int(samples[0, N]), binary=int(n[0]),
                kl_expected_second_moment_ratio=metric(1+samples[:, NOISE]/samples[:, EXACT]),
                kl_observed_second_moment_ratio=metric(samples[:, SAMPLED]/samples[:, EXACT]),
                replacement_rms_relative=metric(np.sqrt(samples[:, ACTUAL_DELTA]/before)),
                total_energy_change_pct=metric(100*(after/before-1)),
                flips=int(samples[0, FLIPS]), flip_pct=metric(100*samples[:, FLIPS]/n),
                flip_energy_pct=metric(100*samples[:, FLIP_ENERGY]/before))


def report(folder, draws=4000):
    data = dict(E510=load(folder, ORDERED, measure=game),
                E516=load(folder, SOURCES['cloud-curve-e398'], measure=game))
    counts = np.random.default_rng(561).multinomial(GAMES, np.full(GAMES, 1/GAMES), size=draws)
    weights = np.vstack((np.ones(GAMES), counts))
    # The original and ordered curves both pin curve_plan.REGISTRATIONS.
    # Resample whole registration indices together across all eight lanes.
    combined = {key: val.sum(axis=0) for key, val in data.items()}
    combined['pooled'] = sum(combined.values())
    require([tuple(x) for x in combined['pooled'][:, :, 0, 0, :2].sum(0)] ==
            [(343538, 140699), (843031, 425668)], 'Unexpected ordinary or binary choice count')
    results = {}
    for label, cohort in combined.items():
        samples = (weights @ cohort.reshape(GAMES, -1)).reshape(draws+1, *cohort.shape[1:])
        results[label] = {seat: {d: {str(f): summarize(samples[:, s, i, j])
                                      for j, f in enumerate(FRACTIONS)}
                                 for i, d in enumerate(DIRECTIONS)} for s, seat in enumerate(SIDES)}
    return dict(draws=draws, seed=561, cohorts=results,
                note='Per-decision actor logit gradients before aggregation, conditional on the fitted '
                     'directions. Sibling is the independent update. Own uses the recorded actions.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
