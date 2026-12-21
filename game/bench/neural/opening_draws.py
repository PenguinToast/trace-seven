"""E957. Estimate the return to favoring a policy using logged sampling randomness.

Operator game/, CPU only. Run opening_draws.py STRIDE_ATTEMPT E954_CAPTURE.
The first random draw of each seat encourages keep in its lower half and
mulligan in the upper half. Conditioning on the half preferred by a frozen
pre-choice score changes the sampling rule, without forcing an action.
"""
from hashlib import sha256
from io import BytesIO
import argparse
import json
from pathlib import Path
import random
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from registration_capture import captures, ORDINARY, ROUNDS, schedules, require
from registration_report import cluster, read
from registration_transfer import ORIGINAL


def draw(seed, deal, i, side):
    # Same first 24 bits as arena._draws. The global index survives sharding.
    key = [seed, deal, i, side]
    return random.Random(json.dumps(key)).getrandbits(24) / (1 << 24)


def samples(attempt, source):
    raw = source.read_bytes()
    require(sha256(raw).hexdigest() == ORIGINAL, 'Expected E954')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        expected = json.loads(str(data['receipts']))
    rows = read(source, ORIGINAL)
    u = np.empty(rows.shape[:-1], dtype=np.float64)
    keep = np.empty_like(u, dtype=bool)
    entries = captures(attempt, opening_moves=True)
    require(len(entries) == len(expected) == len(rows), 'Missing assignments')
    for model, (proof, points) in enumerate(entries):
        require(all(proof[k] == expected[model][k] for k in ('job', 'lane', 'markers', 'parent'))
                and len(points) == ROUNDS, 'Unmatched publication')
        seed = schedules.SEEDS[proof['job']][model % 2]
        for age, (work, actions, labels, marker) in enumerate(points):
            deal = json.loads(work)['seed']
            require(marker == proof['markers'][age] and np.array_equal(
                rows[model, age, :, :, 1].flatten(), labels), 'Results changed')
            a = np.asarray(actions)
            require(a.shape == (ORDINARY, 2) and np.isin(a, (0, 1)).all(), 'Wrong first two moves')
            keep[model, age] = a == 0
            for i in range(ORDINARY):
                for seat, side in enumerate(('corp', 'runner')):
                    u[model, age, i, seat] = draw(seed, deal, i, side)
    return rows, u, keep


def estimate(rows, u, keep):
    require(u.shape == keep.shape == rows.shape[:-1] and np.all((0 <= u) & (u < 1)),
            'Unmatched action draws')
    changed, win, value, _, real, other = np.moveaxis(rows, -1, 0)
    z = np.where(u < .5, 1., -1.)
    pref, foil = np.sign(real-.5), np.sign(other-.5)
    residual = win-value
    # Relative to ordinary sampling, the density ratio of keeping only
    # the preferred half is 1 + z * pref. Ties leave sampling unchanged.
    def gain(direction, valid):
        return cluster(direction*z*residual, valid)

    all_deals = np.ones_like(keep, dtype=bool)
    paired = changed > 0
    require(paired.any(), 'Need changed registrations')
    return dict(n=int(u.size), low=int((z == 1).sum()),
                low_keep=float(keep[z == 1].mean()), high_keep=float(keep[z == -1].mean()),
                balance=cluster(z*(value-.5), all_deals),
                keep_bias=gain(1, all_deals), favor=gain(pref, all_deals),
                raw=cluster(pref*z*(win-.5), all_deals), paired=int(paired.sum()),
                different=int(((pref != foil) & paired).sum()),
                favor_over_foil=gain(pref-foil, paired))


def report(rows, u, keep):
    # Round zero uses the parent. Undo the .6 reporting temperature.
    # FP32 opening estimates can differ from BF16 batched training.
    p = rows[:, 0, ..., 4]
    q = p**.6 / (p**.6+(1-p)**.6)
    wrong = (u[:, 0] < q) != keep[:, 0]
    require(wrong.mean() < .02 and np.max(np.abs(u[:, 0]-q)[wrong], initial=0.) < .1,
            'Draws do not reconstruct opening actions')
    out = dict(check=dict(n=int(q.size), disagreements=int(wrong.sum()),
                          max_distance=float(np.max(np.abs(u[:, 0]-q)[wrong], initial=0.))))
    for i, seat in enumerate(('corp', 'runner')):
        out[seat] = estimate(rows[..., i, :], u[..., i], keep[..., i])
    return out


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('source', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(*samples(args.attempt.absolute(), args.source)), allow_nan=False))
