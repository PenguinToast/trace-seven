"""E779. Support for correcting one policy update of lag in two-seat self-play.

Run python -IB bench/neural/lag_credit.py .neural/update-e510 with one BLAS
thread. Frozen sibling scores only. No simulation, training or evaluation.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load
from seat_shift import DIVERGENCE, OTHER, game as validate


SEED, DRAWS = 779, 4000
LIMITS = (16, 32, 128)
COUNT, SPAN, W, W2, OUTSIDE, STEP, SEGMENT = range(7)


def paths(log_ratio, starts):
    """A segment starts at the chosen seat's move, ending just before its next.

    Include intervening opponent choices and extend the last segment to the
    terminal. Ignore moves before this seat first acts. For the joint clock
    every move starts a new segment. Short games remain in every prefix.
    """
    require(log_ratio.ndim == starts.ndim == 1 and len(starts) and starts.dtype.kind in 'iu'
            and starts[0] >= 0 and starts[-1] < len(log_ratio) and np.all(starts[1:] > starts[:-1])
            and np.isfinite(log_ratio).all(), 'Invalid voluntary decision clock')
    span = np.diff(np.r_[starts, len(log_ratio)])
    raw = np.add.reduceat(log_ratio, starts)
    step = np.add.reduceat(np.minimum(log_ratio, 0.), starts)
    segment = np.minimum(raw, 0.)

    def terms(lengths, ratio, moves, blocks):
        w, a, b = np.exp([ratio, moves, blocks])
        require(np.isfinite(w*w).all() and (w > 0).all() and (a <= b+1e-12).all()
                and (b <= np.minimum(w, 1.)+1e-12).all(), 'Invalid likelihood products')
        return np.column_stack((np.ones_like(w), lengths, w, w*w, (w < .8) | (w > 1.2), a, b))

    at = np.minimum([*LIMITS, len(starts)], len(starts))-1
    # First row sums over individual segments. All other rows represent
    # a single prefix per game, so long games have no extra weight there.
    return np.vstack((terms(span, raw, step, segment).sum(0),
                      terms(*(x.cumsum()[at] for x in (span, raw, step, segment)))))


def game(rows, side):
    validate(rows, side)  # E603 checks the game, forced rows and reconstructed sibling probabilities.
    moves = rows[rows[:, 2] > 1]
    log_ratio = moves[:, OTHER] - moves[:, DIVERGENCE]
    return np.stack((paths(log_ratio, np.arange(len(moves))),
                     paths(log_ratio, np.flatnonzero(moves[:, 1] == side))))


def summarize(lanes, draws, *, joint=False):
    out = {}
    for key, data in zip(('single', *map(str, LIMITS), 'whole'), lanes.transpose(2, 0, 1, 3), strict=True):
        totals = data.sum(0)
        n, span, w, w2, outside, step, segment = totals.sum(0)
        row = dict(count=int(n), mean_joint_moves=span/n, mean_weight=w/n,
                   ess_fraction=w*w/(w2*n), outside_20pct=outside/n,
                   step_mass=step/n, segment_mass=segment/n)
        if key != 'single':
            raw = data[..., W]
            row.update(raw_p05_p50_p95=np.quantile(raw, [.05, .5, .95]).tolist(),
                       clip_once_mass=np.minimum(1., raw).mean())
        if not joint:
            gap = draws @ (totals[:, SEGMENT]-totals[:, STEP]) / (draws @ totals[:, COUNT])
            row.update(segment_minus_step=(segment-step)/n, paired95=np.quantile(gap, [.025, .975]).tolist())
        out[key] = row
    return out


def report(folder):
    # E555 authenticates each table and restores interleaved chronology with
    # a stable sort. Resample each registration index once across all lanes.
    cohorts = dict(E510=load(folder, ORDERED, measure=game),
                   E516=load(folder, SOURCES['cloud-curve-e398'], measure=game))
    cohorts['pooled'] = np.concatenate(list(cohorts.values()))
    require(tuple(cohorts['pooled'][:, :, :, 1, 0, COUNT].sum((0, 1))) == (343538, 843031),
            'Wrong voluntary population')
    draws = np.random.default_rng(SEED).multinomial(GAMES, np.full(GAMES, 1/GAMES), size=DRAWS)
    scores = {}
    for name, data in cohorts.items():
        joint = data[:, :, 0, 0]
        require(np.array_equal(joint, data[:, :, 1, 0])
                and np.array_equal(joint[..., 0, COUNT], data[:, :, :, 1, 0, COUNT].sum(2)),
                'Inconsistent joint decision clock')
        scores[name] = dict(joint=summarize(joint, draws, joint=True))
        for side, seat in enumerate(SIDES):
            scores[name][seat] = summarize(data[:, :, side, 1], draws)
    return dict(seed=SEED, draws=DRAWS, registration_indices=GAMES, cohorts=scores,
                note='Joint counts voluntary moves. Seat prefixes count complete intervals between '
                     'same-seat moves including intervening opponent choices. Single pools intervals. '
                     'Clipping caps ratios at one per move, per interval or once per prefix. '
                     'No lambda decay. FP32 reconstruction of BF16 play against a separately fitted '
                     'sibling policy. ESS measures concentration, not independent games. Paired '
                     'intervals condition on the policies. No learning or strength estimate.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False))
