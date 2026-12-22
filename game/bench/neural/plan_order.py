"""E1266. Do the two E1264 openings change the order of subsequent main actions?

Encode validated E1262/E1264 events separately for each slot and draw.
Concatenate the four slots, then stack the three draws, original first.
Use only the original pre-action features. No terminal labels are needed.
"""
from itertools import groupby
from operator import itemgetter
from pathlib import Path
from random import Random
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from plan_actions import KINDS, N
import plan_actions_score as original
import plan_repeat_score as repeat


def encode(events, slot, draw):
    """Return [game, arm, current/next, observed/shuffled, kind].

    Weight each sequence by a decreasing, zero-sum ramp of unit L2 norm.
    A reversal negates the contrast. A permutation of the same multiset
    has mean zero over all orderings. Empty and singleton windows score zero.
    """
    require(type(slot) is type(draw) is int and slot in range(4) and draw in range(3)
            and events.dtype == np.int32 and events.ndim == 2 and events.shape[1] == 6,
            'Invalid order source')
    out = np.zeros((N, 2, 2, 2, KINDS), float)
    prev = (-1, -1, -1)
    for key, rows in groupby(events.tolist(), key=itemgetter(0, 1, 2)):
        i, arm, horizon = key
        require(key > prev and 0 <= i < N and arm in (0, 1) and horizon in (0, 1),
                'Invalid event group')
        kinds = []
        last = -1
        for _, _, _, j, tick, kind in rows:
            require(j == len(kinds) and tick > last and 0 < kind < KINDS, 'Invalid sequence')
            kinds.append(kind)
            last = tick
        prev = key
        n = len(kinds)
        if n < 2:
            continue
        ramp = n-1-2*np.arange(n, dtype=float)
        norm = np.linalg.norm(ramp)
        shuffled = kinds.copy()
        Random(f'plan-order/{slot}/{draw}/{i}/{arm}/{horizon}').shuffle(shuffled)
        for variant, seq in enumerate((kinds, shuffled)):
            out[key+(variant,)] = np.bincount(seq, weights=ramp, minlength=KINDS)/norm
    return out


def forecasts(features, types, gaps, train, held):
    """Fit the two E1262 regressions, independently for each output column.

    The original predictor also builds a winner head. Only its type
    projection and residual ridge steps apply to this diagnostic.
    """
    x, k = features[train], types[train]
    y = gaps[0, train].reshape(len(x), -1)
    inverse = np.linalg.pinv(k, rcond=1e-10)
    x_ref, y_ref = inverse @ x, inverse @ y
    coefficient = original.ridge(x - k @ x_ref, y - k @ y_ref)
    baseline = types[held] @ y_ref
    extended = baseline + (features[held] - types[held] @ x_ref) @ coefficient
    shape = (int(held.sum()), *gaps.shape[2:])
    return baseline.reshape(shape), extended.reshape(shape)


def compare(pair, keep, gaps, baseline, extended):
    """Pair the observed minus shuffled contrast before resampling."""
    result, signals, gains = {}, [], []
    for v, name in enumerate(('observed', 'shuffled')):
        targets = gaps[:, :, v]
        ref, full = baseline[:, v], extended[:, v]
        result[name] = repeat.horizon(pair, keep, targets, ref, full)
        signals.append(repeat.moments(targets)[0])
        gain = (targets[1:]-ref)**2 - (targets[1:]-full)**2
        gains.append(gain.sum(-1).mean(0))
    result['paired'] = dict(signal=pair.estimate(signals[0]-signals[1], keep),
                            gain=pair.estimate(gains[0]-gains[1], keep))
    return result


def summarize(index, slot, active, kinds, features, orders):
    n = N*4
    require(np.array_equal(index, np.tile(np.arange(N), 4))
            and np.array_equal(slot, np.repeat(np.arange(4), N))
            and active.dtype == bool and active.shape == (n,) and kinds.shape == (n, 2)
            and (kinds[active] > 0).all() and not kinds[~active].any()
            and features.shape == (n, 192) and features.dtype == np.float64
            and np.isfinite(features).all() and not features[~active].any()
            and orders.shape == (3, n, 2, 2, 2, KINDS) and orders.dtype == np.float64
            and np.isfinite(orders).all() and not orders[..., 0].any()
            and not orders[:, ~active].any() and np.abs(orders.sum(-1)).max() < 1e-10,
            'Wrong ordered cohort')
    held = index % 3 == 0
    train, keep = ~held & active, active[held]
    require(train.sum() == 1118 and keep.sum() == 557, 'Wrong registration split')
    gaps = orders[:, :, 0] - orders[:, :, 1]
    types = original.contrast(kinds, KINDS)
    baseline, extended = forecasts(features, types, gaps, train, held)
    pair = original.Paired(index[held], slot[held])
    result = {}
    for j, name in enumerate(('current', 'next')):
        result[name] = compare(pair, keep, gaps[:, held, j], baseline[:, j], extended[:, j])
    return dict(fit=int(train.sum()), eligible=int(keep.sum()), registered=int(held.sum()),
                registrations=len(pair.draws[0]), **result)
