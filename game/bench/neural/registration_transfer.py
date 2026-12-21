"""E956. Transfer a frozen model's list response between two independent openings.

The four policies and the E954 list permutations stay fixed. For this
offline comparison only, apply a list effect measured on another deal of
the very same physical registrations. Never substitute a move in play.
"""
from hashlib import sha256
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from registration_report import cluster, read, require


ORIGINAL = 'f6d6c55abd6896763fd73829da3a3c6aa0b1343bbf8dbe57c1ed4182c10cc637'


def align(pairs):
    """Crossed file is indexed by the source of the deal, not the model."""
    actual, crossed = pairs
    require(actual.shape == crossed.shape and len(actual) == 4
            and np.array_equal(actual[..., :2], crossed[..., :2]), 'Different openings or results')
    return crossed[[1, 0, 3, 2]]


def inputs(first, second, pin):
    rows = read(first, ORIGINAL), read(second, pin, cross=True)

    def identities(path, expected):
        raw = path.read_bytes()
        require(sha256(raw).hexdigest() == expected, 'Changed private capture')
        from io import BytesIO
        with np.load(BytesIO(raw), allow_pickle=False) as data:
            proofs = json.loads(str(data['receipts']))
            return str(data['reference']), [(p['job'], p['lane'], p['parent'], p['markers']) for p in proofs]

    # The outer archive can advance during scoring. Every selected marker and
    # parent must remain byte-identical at the next publication.
    require(identities(first, ORIGINAL) == identities(second, pin), 'Unmatched forecasts')
    return rows[0], align(rows)


def dependence(response, other):
    """Share of total squared movement due to variation across chance draws."""
    energy = (response**2+other**2).sum()
    return float(((response-other)**2).sum()/energy) if energy > 0 else None


def compare(data, crossed, *, odds=False):
    valid = data[..., 0] > 0
    require(np.array_equal(valid, crossed[..., 0] > 0), 'Changed donor eligibility')
    y = data[..., 1]
    real, shifted, keep, alt_keep = np.moveaxis(data[..., 2:], -1, 0)
    second, alternate, other_keep, other_alt = np.moveaxis(crossed[..., 2:], -1, 0)

    def scale(p):
        if not odds:
            return p
        x = np.clip(p, 1e-5, 1-1e-5)
        return np.log(x)-np.log1p(-x)

    def back(x):
        return 1/(1+np.exp(-x)) if odds else np.clip(x, 0, 1)

    a, b = scale(real)-scale(shifted), scale(second)-scale(alternate)
    keep_a, keep_b = scale(keep)-scale(alt_keep), scale(other_keep)-scale(other_alt)
    raw = scale(shifted)+b
    donor = back(raw)
    # Transform only the imputed term. Interpolate probabilities in both views.
    mid = (real+donor)/2
    loss = (real-y)**2
    gain = (donor-y)**2-loss
    return dict(n=int(valid.sum()), value_dependence=dependence(a[valid], b[valid]),
                keep_dependence=dependence(keep_a[valid], keep_b[valid]),
                shift_pp=float(100*np.abs(real-donor)[valid].mean()),
                clipped=int((valid & ((raw < 0) | (raw > 1))).sum()) if not odds else None,
                real_over_donor=cluster(gain, valid), real_over_average=cluster((mid-y)**2-loss, valid),
                by_learner=[float(gain[i][v].mean()) for i, v in enumerate(valid)])


def report(actual, crossed):
    out = {}
    for i, seat in enumerate(('corp', 'runner')):
        out[seat] = {name: {kind: compare(actual[:, :, part, i], crossed[:, :, part, i], odds=odds)
                            for kind, odds in (('probability', False), ('log_odds', True))}
                     for name, part in (('all', slice(None)), ('standard', slice(161)), ('open', slice(161, None)))}
    return out


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('original', type=Path)
    parser.add_argument('crossed', type=Path)
    parser.add_argument('sha256')
    args = parser.parse_args()
    print(json.dumps(report(*inputs(args.original, args.crossed, args.sha256)), allow_nan=False))
