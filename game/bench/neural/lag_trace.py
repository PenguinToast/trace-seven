"""E781. Rehearse bounded off-policy credit with both seats' decisions in order.

From game/ run python -IB bench/neural/lag_trace.py .neural/update-e510.
Hold the parent value estimates fixed to isolate the effect of the ratios.
The offline rehearsal never writes a policy, changes behavior or replays a game.
"""
import argparse
import json
from math import exp
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from lag_credit import DIVERGENCE, OTHER, ORDERED, SIDES, SOURCES, load, validate


def trace(seat, voluntary, values, log_ratio, side, result, *, per_move=False):
    """Return actor advantages and critic targets in that seat's row order.

    The input is one joint trajectory. Values and result use the acting
    seat's perspective. A ratio spans the chosen action and intervening
    opposing choices. Forced rows receive a target with only their remaining
    suffix and never advance the lambda clock. Both rho and c cap at one.
    For zero lag the recursions reduce to learning.credit(.8, .95).
    """
    require(side in (0, 1) and result in (-1, 1) and seat.ndim == 1
            and seat.shape == voluntary.shape == values.shape == log_ratio.shape
            and voluntary.dtype.kind == 'b' and set(seat.tolist()) == {0, 1}
            and (np.abs(values) <= 1.).all() and np.isfinite(log_ratio).all()
            and not log_ratio[~voluntary].any(), 'Invalid joint trajectory')
    n = int(np.count_nonzero(seat == side))
    advantages = np.empty(n, dtype=np.float32)
    returns = np.empty_like(advantages)
    a = v = float(result)
    suffix = 0.
    for i in range(len(seat)-1, -1, -1):
        r = float(log_ratio[i])
        suffix += min(0., r) if per_move else r
        if seat[i] != side:
            continue
        n -= 1
        old = float(values[i])
        weight = exp(min(0., suffix))
        change = weight * (a - old)
        target = v if weight == 1. else old + weight * (v - old)
        advantages[n], returns[n] = change, target
        if voluntary[i]:
            a = old + .8 * change
            v = old + .95 * (target - old)
            suffix = 0.
    return advantages, returns


def measure(rows, side):
    validate(rows, side)
    ratio = rows[:, OTHER] - rows[:, DIVERGENCE]
    chosen = rows[:, 1] == side
    voluntary = rows[:, 2] > 1
    seat, use = rows[:, 1], voluntary[chosen]
    args = seat, voluntary, rows[:, 5]
    win = rows[chosen, 4][0]
    base, ordinary = trace(*args, np.zeros_like(ratio), side, win)
    a = base[use].astype(float)
    rows_out = []
    for per_move in (True, False):
        adjusted, returns = trace(*args, ratio, side, win, per_move=per_move)
        b = adjusted[use].astype(float)
        shift = returns.astype(float)-ordinary
        require((np.abs(returns) <= 1.).all() and (np.abs(b) <= 2.).all(), 'Unbounded credit')
        rows_out.append([len(b), len(shift), a@a, b@b, a@b, (b-a)@(b-a),
                         np.count_nonzero(a*b < 0), shift@shift])
    return np.array(rows_out)


def report(folder):
    lanes = [load(folder, jobs, measure=measure) for jobs in (ORDERED, SOURCES['cloud-curve-e398'])]
    result = {}
    for name, raw in zip(('E510', 'E516', 'pooled'), (*lanes, np.concatenate(lanes)), strict=True):
        result[name] = {}
        for seat, both in zip(SIDES, raw.sum((0, 1)), strict=True):
            summary = {}
            for cap, sums in zip(('move', 'interval'), both, strict=True):
                count, rows, a2, b2, ab, diff, flips, shifts = sums
                require(min(count, rows, a2, b2) > 0, 'Missing seat credit')
                summary[cap] = dict(choices=int(count), rows=int(rows), sign_flips=int(flips),
                                    cosine=ab/np.sqrt(a2*b2), rms_ratio=np.sqrt(b2/a2),
                                    relative_change=np.sqrt(diff/a2), value_target_rms=np.sqrt(shifts/rows))
            result[name][seat] = summary
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False))
