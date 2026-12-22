"""E1374. Historical sensitivity of the planned paired comparison.

Use the same CPU environment as scaling_tenth.py. No new games, future
checkpoint results or changes to the E1365 and E1370 decision criteria.
"""
from hashlib import sha256
import json
from math import ceil, sqrt
from statistics import NormalDist

import numpy as np

from checkpoint_window import require
import circuit_growth
import scaling_tenth as history
from scorecard import Z


SUMMIT = dict(report='da7c2729a36690ec56c7644e655811e774dee7e3cc7ff6a0ed927a4c3e03e890',
              end='c73b12009e1c2b9e72ff9adf814543846a81459d30d7238c921daaa3b650cff8',
              outcomes='11460fa42fa3d8958dbff8e915dbc1e70e99f6264981e4da372b97b31cdc6356')
E1358 = '01305ce41ad923641ce06a2d3a19b70a19b9bd7e82e7c605e1fd5f31562bb7eb'
NORMAL = NormalDist()
EFFECTS = (1, 3, 5)


def measured():
    hours, data, draws = history._assemble(SUMMIT)
    clocks = history._clocks(hours)
    original = dict(courses=history.COURSES, opponents=history.FINAL, historical=history.E1294,
                    hours=hours, games_per_half_per_learner=history.HALF, games_per_learner=2*history.HALF,
                    training_gpu_hours_per_learner=clocks, summit=SUMMIT,
                    results={s: history.compare(data[s], draws, clocks) for s in history.SIDES})
    raw = json.dumps(original, sort_keys=True, allow_nan=False).encode()
    require(sha256(raw).hexdigest() == E1358, 'Changed historical study')
    return data, draws[1]


def sensitivity(delta, families):
    """One matched course. Keep both sibling policies and all rivals on each opening."""
    require(delta.ndim == 3 and delta.shape[:2] == (4, 144) and delta.shape[-1] in (1, 3)
            and np.isin(delta, [-1, 0, 1]).all(), 'Expected paired binary differences')
    cells = delta.mean(-1)
    grids = cells.reshape(2, 2, 144).mean(axis=1)
    se = 50*sqrt(grids.var(axis=1, ddof=1).sum()/144)
    published = circuit_growth.estimate(grids.tolist(), 1)
    require(se > 0 and published['paired95_pp'] is not None
            and np.allclose(published['paired95_pp'], 100*cells.mean()+np.array([-Z, Z])*se),
            'Wrong paired sampling unit')
    lower, upper = np.quantile(100*(families@cells.mean(0)), [.025, .975])
    # Assume an additive shift of the mean at the observed standard error.
    minimum = (Z+NORMAL.inv_cdf(.8))*se
    return dict(se=se, half_width=Z*se, family_half_width=float((upper-lower)/2),
                detect80=minimum, changed=float(np.mean(delta != 0)),
                at={k: NORMAL.cdf(k/se-Z) for k in EFFECTS})


def redraw(rows):
    """Same faster-minus-slower comparison on the next shuffle, weights unchanged."""
    require(rows.ndim == 5 and rows.shape[:4] == (10, 4, 3, 144), 'Wrong repeat schedule')
    # A1 and B0 used the higher rate. Each comparison has one sibling per arm per grid.
    contrast = 100*(rows[:, [1, 2]].astype(float)-rows[:, [0, 3]]).mean(-1)
    first, repeat = contrast[:-1, :, -1], contrast[1:, :, 0]
    shift = repeat.mean((1, 2))-first.mean((1, 2))
    # Compare on the same physical list pairs, so difference first within each pair.
    se = np.sqrt((repeat-first).var(2, ddof=1).sum(1)/144)/2
    require((se > 0).all(), 'No variation across repeated deals')
    return dict(changes=shift.tolist(), median_absolute=float(np.median(abs(shift))),
                sign_flips=int((first.mean((1, 2))*repeat.mean((1, 2)) < 0).sum()),
                outside=int((abs(shift) > Z*se).sum()))


def profile(table, families, indices):
    rows = table[..., 0, list(indices)]
    require(rows.shape == (10, 4, 3, 144, len(indices)) and np.isin(rows, [0, 1]).all(),
            'Incorrect paired layouts')
    diagnostics = [sensitivity(row[:, -1].astype(float)-row[:, 0], families) for row in rows]

    def range3(x):
        return [float(f(x)) for f in (np.min, np.median, np.max)]

    scales = {k: range3([r[k] for r in diagnostics])
              for k in ('se', 'half_width', 'family_half_width', 'detect80', 'changed')}
    scales['sensitivity'] = {k: range3([r['at'][k] for r in diagnostics]) for k in EFFECTS}
    # Hypothetical independent matched layouts with equal variance. No claim
    # that repeating the very same decks creates new families or learners.
    scales['equivalent_panels80'] = {k: ceil((scales['detect80'][1]/k)**2) for k in EFFECTS}
    return dict(scales=scales, handoffs=redraw(rows))


def report():
    data, families = measured()
    return {side: {name: profile(data[side], families, history.FIELDS[name])
                   for name in ('transfer', 'hard')} for side in history.SIDES}


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
