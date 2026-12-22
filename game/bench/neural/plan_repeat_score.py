"""E1264. Paired repeatability conditional on the full original deal.

Draw 0 is the pinned E1262 experiment. Keep its models fixed, use all
three independent continuations for repeatability, and only draws 1 and
2 for new errors and wins. No estimate implies knowledge of hidden cards
or tests whether either player intended the downstream action sequence.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import plan_actions_score as original


PINS = (
    'dab9fd103684bbfb8632b4b14e9f6f8665e10ca13f00d816de2995e2c04b3d8c',
    '86b04a90c4f94fa3c0082e76d46223635176f3b12ed673c02a04e88b07fbba9d',
    '96db8a7328c7bdff06137c8cacd8bccb1fa1a1c99e95bf9c909e89a049c9873e',
    '2a9df8e5733f5ae8dbace1aa41178152cce4b3276d38ec52acbec53ad0562098',
)
ORIGINAL = '3d677dfb049df3441eb9e6c6c9533d8380bc2ac5b11dbca1f685f3c79f25d4c0'


def check_original(index, slot, active, kinds, features, counts, wins):
    """Require the entire sorted E1262 report. Use the original single BLAS thread."""
    reached = counts[:, :, 1].sum(-1) > 0
    result = original.evaluate(index, slot, wins, active, features, kinds, counts, reached)
    raw = json.dumps(dict(pins=list(PINS), **result), sort_keys=True, allow_nan=False).encode()
    require(sha256(raw).hexdigest() == ORIGINAL, 'Failed to reproduce the E1262 report')


def fraction(pair, keep, numerator, denominator):
    """Ratio of means with the same registration draws for both terms.

    Suppress an unresolved denominator and never clip noisy estimates to
    [0, 1]. Omit the ratio interval if a resample changes denominator sign.
    """
    def totals(x):
        return np.bincount(pair.groups[keep], weights=x[keep], minlength=144)

    a, b = totals(numerator), totals(denominator)
    bottom = pair.draws @ b
    if b.sum() <= 0 or np.quantile(bottom, .025) <= 0:
        return None
    interval = None
    if (bottom > 0).all():
        interval = np.quantile((pair.draws @ a)/bottom, [.025, .975]).tolist()
    return dict(mean=float(a.sum()/b.sum()), interval95=interval)


def moments(gaps):
    """Per game, average each distinct pair once. Squaring the three-draw
    sample mean would also count one third of the within-deal noise.
    """
    require(gaps.ndim == 3 and gaps.shape[0] == 3 and np.isfinite(gaps).all(), 'Expected three draws')
    a, b, c = gaps.astype(float, copy=False)
    signal = (a*b + a*c + b*c).sum(-1)/3
    total = (a*a + b*b + c*c).sum(-1)/3
    return signal, total


def repeatability(pair, keep, signal, total):
    return dict(n=int(keep.sum()), signal=pair.estimate(signal, keep), total=pair.estimate(total, keep),
                repeatable_fraction=fraction(pair, keep, signal, total))


def horizon(pair, keep, gaps, kind, extended, *, exclude=None):
    require(gaps.shape[1:] == kind.shape == extended.shape and len(keep) == len(kind),
            'Misaligned predictors')
    if exclude is not None:
        # Remove both opening kinds from the targets and each forecast.
        # Same-kind proposals remove only one category. No refitting.
        use = np.ones_like(kind, dtype=bool)
        use[np.arange(len(keep))[:, None], exclude] = False
        gaps, kind, extended = gaps*use, kind*use, extended*use
    signal, total = moments(gaps)

    def loss(prediction):
        # Average two squared errors, preserving within-deal variation.
        return ((gaps[1:]-prediction)**2).sum(-1).mean(0)

    zero, base, full = map(loss, (0., kind, extended))
    differences = dict(kind=zero-base, extended=zero-full, incremental=base-full)
    new = dict(zero=pair.estimate(zero, keep), kind=pair.estimate(base, keep),
               extended=pair.estimate(full, keep), gain=pair.estimate(base-full, keep),
               kind_vs_zero=pair.estimate(zero-base, keep), extended_vs_zero=pair.estimate(zero-full, keep),
               fraction_explained={k: fraction(pair, keep, v, signal) for k, v in differences.items()})
    return dict(**repeatability(pair, keep, signal, total), new=new)


def play(pair, active, wins, scores):
    """Count two new outcomes for each opening. Keep absent roots and ties at A."""
    require(wins.shape == (2, len(active), 2) and np.isin(wins, (0, 1)).all()
            and np.array_equal(wins[:, ~active, 0], wins[:, ~active, 1]), 'Wrong new outcomes')
    a, b = wins.astype(np.int64, copy=False).transpose(2, 0, 1)
    all_games = np.ones_like(active)
    heads, picked = {}, {}
    for name in ('plan', 'terminal'):
        pred = scores[name]
        require(pred.shape == active.shape and np.isfinite(pred).all(), 'Invalid frozen ranking')
        use = active & (pred < 0)
        result = picked[name] = np.where(use, b, a)
        change = result-a
        heads[name] = dict(switches=int(use.sum()), wins=int(result.sum()), by_draw=result.sum(1).tolist(),
                           gained=int((change > 0).sum()), lost=int((change < 0).sum()),
                           vs_favorite=pair.estimate(100.*change.mean(0), all_games))
    return dict(n=a.size, openings=len(active), favorite=int(a.sum()), alternative=int(b.sum()),
                favorite_by_draw=a.sum(1).tolist(), heads=heads,
                plan_minus_terminal=pair.estimate(100.*(picked['plan']-picked['terminal']).mean(0), all_games))


def validate(index, slot, active, kinds, features, counts, wins):
    n = 1720
    require(all(np.issubdtype(arr.dtype, np.integer) for arr in (index, slot, kinds, counts, wins))
            and np.array_equal(index, np.tile(np.arange(430), 4))
            and np.array_equal(slot, np.repeat(np.arange(4), 430))
            and active.shape == (n,) and active.dtype == bool and kinds.shape == (n, 2)
            and ((kinds[active] > 0) & (kinds[active] < 128)).all() and not kinds[~active].any()
            and features.shape == (n, 192) and features.dtype == np.float64
            and np.isfinite(features).all() and not features[~active].any()
            and counts.shape == (3, n, 2, 2, 128) and (counts >= 0).all()
            and not counts[..., 0].any() and not counts[:, ~active].any()
            and wins.shape == (3, n, 2) and np.isin(wins, (0, 1)).all()
            and np.array_equal(wins[:, ~active, 0], wins[:, ~active, 1]), 'Wrong paired cohort')


def summarize(index, slot, active, kinds, features, counts, wins):
    validate(index, slot, active, kinds, features, counts, wins)
    wins = wins.astype(np.int64, copy=False)
    check_original(index, slot, active, kinds, features, counts[0], wins[0])
    held = index % 3 == 0
    train, keep = ~held & active, active[held]
    types = original.contrast(kinds, 128)
    gaps = counts[:, :, 0].astype(float) - counts[:, :, 1]
    terminal = wins[:, :, 0] - wins[:, :, 1]
    kind, extended, scores = original.predict(features[train], types[train], gaps[0, train],
                                              terminal[0, train].astype(float), features[held], types[held])
    pair = original.Paired(index[held], slot[held])
    results = {}
    for j, name in enumerate(('current', 'next')):
        args = (pair, keep, gaps[:, held, j], kind[:, j], extended[:, j])
        results[name] = dict(all=horizon(*args), other=horizon(*args, exclude=kinds[held]))
    results['terminal'] = repeatability(pair, keep, *moments(terminal[:, held, None]))
    results['play'] = play(pair, keep, wins[1:, held], scores)
    return dict(original_sha256=ORIGINAL, fit=int(train.sum()), eligible=int(keep.sum()),
                registered=int(held.sum()), registrations=len(pair.draws[0]), **results)
