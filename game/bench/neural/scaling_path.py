"""Learning curves with separate within-deal and unchanged-weight transitions.

Run scaling_path.py --advance MIDPOINT_SHA [--terminal END_SHA] from the
CPU operator. Reconstruct E1358 and validate the Traverse and Advance panels
in the same reference frame before adding either to the curve.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import FIELDS, LANES, MID, ROUNDS, SIDES, align, interval, panels, require, resample
from course_trend import slope
import fork_precision as old
from pooled_growth import read


COURSES = (*old.history.COURSES, 'traverse', 'advance')
TRAVERSE = '1b876a25cc64ab6e8879dd0d235148fdacdf46dd08cde61ad33b93f6b8c19852'
GAMES = 103680


def checkpoints(proof, age):
    return [points[f'{lane}-{age}']['sha'] for _, points in sorted(proof['panels'].items()) for lane in LANES]


def collect(advance, terminal=None):
    past, crossed = old.measured()
    raw = (panels.study(summit=True).root/'through-240.json').read_bytes()
    require(sha256(raw).hexdigest() == old.SUMMIT['end'], 'Changed Summit')
    last = json.loads(raw)
    keys = None
    data = {s: list(past[s]) for s in SIDES}
    seen = set()
    for name in COURSES:
        field = panels.study(**{name: True})
        if name in ('traverse', 'advance'):
            pin = TRAVERSE if name == 'traverse' else terminal or advance
            age = MID if name == 'advance' and not terminal else ROUNDS
            if name == 'advance' and terminal:
                require(sha256((field.root/'through-120.json').read_bytes()).hexdigest() == advance,
                        'Changed Advance midpoint')
                earlier = json.loads((field.root/'through-120.json').read_bytes())
            proof, rows = read(field, age, pin, midpoint=(age == MID))
            if name == 'advance' and terminal:
                require(all(checkpoints(earlier, t) == checkpoints(proof, t) for t in (0, MID)),
                        'Different mid-course policies')
            require(checkpoints(last, ROUNDS) == checkpoints(proof, 0)
                    and proof['reference'] == last['reference']
                    and proof['linux_reference'] == last['linux_reference']
                    and field.plan.PAST_SHA == panels.study(summit=True).plan.PAST_SHA
                    and [field.rule.rate(job, i) for job in rows for i in range(2)] ==
                    [3e-6, 6e-6, 6e-6, 3e-6], 'Broken ordinary handoff')
            pairs, scores = align(rows, [0, MID] if age == MID else [0, MID, ROUNDS])
            require(keys is None or pairs == keys, 'Changed grid')
            keys = pairs
            for s in SIDES:
                data[s].append(scores[s])
            last = proof
        else:
            proof = json.loads((field.root/'through-240.json').read_bytes())
        hashes = {h for group in proof['controls'].values() for h in group.values()}
        require(len(hashes) == 8 and hashes.isdisjoint(seen), 'Overlapping development controls')
        seen.update(hashes)
    draws = resample(keys, draws=8000)
    require(np.array_equal(draws[1], crossed), 'Different crossed registration grid')
    return data, draws


def measure(x, y, draws):
    # x counts half-courses. Match the same four policies, all sibling
    # evaluations and all opponents when resampling a registration.
    require(len(y) in (35, 36) and x[0] == 0 and x.shape == (len(y),) and y.shape[1:] == (4, 144), 'Invalid trajectory')
    gap = np.diff(x)
    require(set(gap) == {0, 1} and np.array_equal(np.flatnonzero(gap == 0), np.arange(2, len(x)-1, 3)),
            'Missing repeated endpoint or training interval')
    delta = np.diff(y, axis=0)
    within = delta[gap == 1].sum(0)
    redraw = delta[gap == 0]
    require(np.allclose(within+redraw.sum(0), y[-1]-y[0]), 'Inconsistent movement')

    def estimate(values):
        cell = values.mean(0)
        return dict(paired=interval(cell.mean(), draws[0] @ cell),
                    family=interval(cell.mean(), draws[1] @ cell),
                    learners=values.mean(axis=1).round(3).tolist())

    def fit(lo, hi):
        return np.einsum('i,ijk->jk', slope(x[lo:hi]), y[lo:hi])

    trend = fit(0, None)
    recent = fit(18, None)
    starts = np.arange(0, len(y)-2, 3)
    gains = (y[starts+2]-y[starts]).mean((1, 2))
    return dict(fit=estimate(trend), recent=estimate(recent),
                per_100k=estimate(trend*200000/(x[-1]*GAMES)),
                matched_sum=estimate(within), redraw_sum=estimate(redraw.sum(0)),
                mean_course=estimate(within*2/x[-1]),
                median_absolute_redraw=float(np.median(np.abs(redraw.mean((1, 2))))),
                median_absolute_full_course=float(np.median(np.abs(gains))),
                latest=estimate(y[-1]), since_start=estimate(y[-1]-y[-1-(int(x[-1])%2 or 2)]))


def report(advance, terminal=None):
    data, draws = collect(advance, terminal)
    x = np.array([2*i+t for i in range(12) for t in range(2 if i == 11 and not terminal else 3)])
    out = {}
    for side in SIDES:
        grid = np.concatenate(data[side], axis=1).transpose(1, 0, 2, 3, 4)
        require(grid.shape == (len(x), 4, 144, 2, 4) and np.isin(grid, [0, 1]).all(), 'Wrong shape')
        out[side] = {}
        for label, rivals in FIELDS.items():
            net, ctrl = (np.take(grid[:, :, :, actor], rivals, axis=-1) for actor in (0, 1))
            require((ctrl[:, ::2] == ctrl[:, 1::2]).all() and
                    (np.diff(ctrl, axis=0)[np.diff(x) == 1] == 0).all(), 'Unmatched baseline')
            y, h = 100*net.mean(-1), 100*ctrl.mean(-1)
            out[side][label] = dict(raw=measure(x, y, draws), relative=measure(x, y-h, draws),
                                    wins=net.sum((1, 2, 3)).tolist(), games=int(net[0].size),
                                    control=ctrl[:, ::2].sum((1, 2, 3)).tolist(), controls=int(ctrl[0, ::2].size))
    return dict(courses=COURSES, games=(x*(GAMES//2)).tolist(), seats=out, earlier=old.E1358,
                traverse=TRAVERSE, advance=advance, terminal=terminal)


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('--advance', required=True)
    cli.add_argument('--terminal')
    print(json.dumps(report(**vars(cli.parse_args())), allow_nan=False, sort_keys=True))
