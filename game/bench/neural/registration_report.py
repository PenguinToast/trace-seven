"""E954. Does a real opposing list predict results better than a matched substitution?

Run python -IB bench/neural/registration_report.py CAPTURE SHA256 on CPU.
All estimates are about forecasts. There are no hypothetical outcomes here.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from registration_capture import COLUMNS, ORDINARY, ROUNDS, LANES, schedules, require


def read(path, pin, *, cross=False):
    payload = path.read_bytes()
    require(sha256(payload).hexdigest() == pin, 'Unexpected capture digest')
    with np.load(BytesIO(payload), allow_pickle=False) as data:
        require(data['columns'].tolist() == list(COLUMNS) and str(data['table']) == schedules.TABLE,
                'Unexpected table or field order')
        proofs = json.loads(str(data['receipts']))
        rows = data['scores']
        models = data['models'].tolist() if 'models' in data else [p['parent'] for p in proofs]
        require(len(proofs) == 4 and models == [proofs[i ^ int(cross)]['parent'] for i in range(4)],
                'Wrong predictor assignment')
    require([(a['job'], a['lane']) for a in proofs] == [(k, j) for k in schedules.SEEDS for j in LANES]
            and len({a['parent'] for a in proofs}) == 4 and len({a['archive'] for a in proofs}) == 2
            and all(len(a['markers']) == ROUNDS for a in proofs)
            and len({m for a in proofs for m in a['markers']}) == 4*ROUNDS, 'Wrong training streams')
    require(rows.shape == (4, ROUNDS, ORDINARY, 2, len(COLUMNS)) and np.isfinite(rows).all()
            and np.array_equal(rows[..., 0], rows[..., 0].astype(int))
            and (rows[..., 0] >= 0).all() and (rows[..., 0] == rows[0, ..., 0]).all()
            and np.isin(rows[..., 1], [0, 1]).all() and (rows[..., 1].sum(-1) == 1).all()
            and ((rows[..., 2:] >= 0) & (rows[..., 2:] <= 1)).all(), 'Inconsistent opening forecasts')
    fixed = rows[rows[..., 0] == 0]
    require(np.array_equal(fixed[:, 2::2], fixed[:, 3::2]), 'Changed identical lists')
    return rows


def cluster(delta, valid):
    """Resample complete rounds with all four learners and every matched substitution."""
    total = np.where(valid, delta, 0.).sum(axis=(0, 2))
    counts = valid.sum(axis=(0, 2))
    require((counts > 0).all(), 'Missing registration round')
    draw = np.random.default_rng(954).integers(len(total), size=(4000, len(total)))
    boot = total[draw].sum(1)/counts[draw].sum(1)
    return dict(mean=float(total.sum()/counts.sum()), interval=np.quantile(boot, [.025, .975]).tolist())


def fit(m):
    """Fit the true-list share in a bounded mixture using only the source data."""
    eligible = m[m[..., 0] > 0]
    diff = eligible[:, 2]-eligible[:, 3]
    scale = diff @ diff
    require(scale > 0, 'Unidentifiable list coefficient')
    return float(np.clip((diff @ (eligible[:, 1]-eligible[:, 3]))/scale, 0, 1))


def transfer(rows):
    # Estimate one share on the first 24 rounds of A. Freeze for the later B
    # games, and vice versa. No tuning by identity, target deal or result.
    split = rows.shape[1]//2
    late = rows[:, split:]
    alpha = [fit(rows[2:, :split]), fit(rows[:2, :split])]
    mix = np.repeat(alpha, 2)[:, None, None]
    actual, alternate, outcome = (late[..., i] for i in (2, 3, 1))
    blended = alternate + mix*(actual-alternate)
    gain = (actual-outcome)**2 - (blended-outcome)**2
    valid = late[..., 0] > 0
    return dict(weight_for_a_b=alpha, n=int(valid.sum()), mix_gain=cluster(gain, valid))


def analyze(rows):
    eligible = rows[..., 0] > 0
    _, won, actual, other, keep, swap = np.moveaxis(rows, -1, 0)
    a = (actual-won)**2
    b = (other-won)**2
    mid = ((actual+other)*.5-won)**2
    return dict(n=int(eligible.sum()), excluded=int((~eligible).sum()),
                copies=float(rows[..., 0][eligible].mean()),
                keep_pp=float(np.abs(keep-swap)[eligible].mean()*100),
                value_pp=float(np.abs(actual-other)[eligible].mean()*100),
                actual_brier=float(a[eligible].mean()), alternate_brier=float(b[eligible].mean()),
                actual_gain=cluster(b-a, eligible), half_mix_gain=cluster(a-mid, eligible),
                by_learner=[float((b-a)[i][v].mean()) for i, v in enumerate(eligible)])


def report(rows):
    result = {}
    for side, name in enumerate(('corp', 'runner')):
        data = rows[:, :, :, side]
        result[name] = dict(combined=analyze(data), standard=analyze(data[:, :, :161]),
                            open=analyze(data[:, :, 161:]), transfer=transfer(data))
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('capture', type=Path)
    parser.add_argument('pin')
    args = parser.parse_args()
    print(json.dumps(report(read(args.capture, args.pin)), allow_nan=False))
