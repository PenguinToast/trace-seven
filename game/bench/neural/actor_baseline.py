"""Test a pre-action baseline using only forecasts from an independent fit.

Minimize the mean squared norm of the per-prompt score term in logit
space on rotation zero. Freeze coefficients for rotation one. The target
is the existing actor advantage, without changing any bootstrap. This
is a variance proxy at the behavior policy, not a PPO learning result.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from paired_credit import advantage, paired, rotations


def features(history):
    """The latest opposing forecast is a training-only control variate."""
    g = history
    return np.column_stack((np.ones_like(g.own), g.own, g.gap))


def estimate(train):
    """Fit using score weights and actor credit from other deals only."""
    x = np.concatenate([features(g) for g in train])
    y = np.concatenate([advantage(g.own, g.result) for g in train])
    w = np.sqrt(np.concatenate([g.norm for g in train]))
    if not w.any():
        raise ValueError('Expected nonzero policy gradients')
    def fit(columns):
        ids = list(columns)
        b = np.linalg.lstsq(w[:, None]*x[:, ids], w*y, rcond=None)[0]
        slopes = np.zeros(x.shape[1])
        slopes[ids] = b
        return slopes
    return dict(own=fit([0, 1]), gap=fit([2]), joint=fit([0, 1, 2]))


def score(train, validation):
    weights = estimate(train)
    scores = []
    for g in validation:
        a = advantage(g.own, g.result)
        adjustment = features(g) @ np.stack(list(weights.values())).T
        changed = a[:, None] - adjustment
        scores.append([len(a), g.norm @ a**2, *(g.norm @ changed**2),
                       *(a[:, None]*changed < 0).sum(axis=0)])
    m = np.array(scores)
    def relative(k, j):
        # Ratio of sums, one cluster per complete game. Keeping all
        # decisions from a game together matters in the final turns.
        return paired(m[:, j], m[:, k] - m[:, j])
    out = {}
    for i, (key, value) in enumerate(weights.items()):
        out[key] = dict(coefficients=value.tolist(), vs_unadjusted=relative(i+2, 1),
                        sign_changes=m[:, i+5].sum()/m[:, 0].sum())
    return dict(games=len(validation), decisions=int(m[:, 0].sum()), **out,
                joint_vs_own=relative(4, 2))


def report(folder):
    files, (first, second) = rotations(folder)
    return dict(inputs=files, results={seat: score(a, b) for seat, a, b in
                                      zip(('corp', 'runner'), first, second, strict=True)})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
