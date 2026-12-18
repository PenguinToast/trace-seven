"""Training-only adjustment of verified Scratch advantages (E277 fit, E280).

The actor only saw its own seat. Merge recorded histories after the
independent audit and any TS repairs. Never re-evaluate an opponent
on the current state or use the next opposing forecast.
"""
import hashlib
import struct

import numpy as np


# Fit once on the separate E195c opening rotation, before these deals.
# Each row is (intercept, acting value, sign-adjusted opponent gap).
COEFFICIENTS = (
    (-0.008293519339880442, -0.0043481681546898715, 0.17397961928399294),
    (-0.010177029480773052, -0.017201384728265264, 0.1157563981011946),
)
SEATS = ('corp', 'runner')
UNPICKED = struct.pack('<hh', -1, 0)


def _verify(pair, tapes, trace, expected):
    """Bind counts to the accepted interleaving, including repeated menu choices."""
    total = len(trace)
    if total != sum(len(seq.rows) for seq in pair) or pair[0].result != -pair[1].result:
        raise ValueError('Incomplete paired game')
    ordered = [None] * total
    for side, (seq, tape) in enumerate(zip(pair, tapes, strict=True)):
        prior = getattr(tape, 'prior_counts', None)
        if (not seq.rows or prior is None or len(prior) != len(seq.rows)
                or len(seq.behavior) != len(seq.rows) or len(seq.advantages) != len(seq.rows)):
            raise ValueError('Missing paired history')
        last = 0
        for i, (row, count) in enumerate(zip(seq.rows, prior, strict=True)):
            if (type(count) is not int or not last <= count <= len(pair[1-side].rows)
                    or ordered[i+count] is not None or row[4] != side
                    or row.dtype != np.dtype('<i2') or row.ndim != 1
                    or not row.flags.c_contiguous):
                raise ValueError('Invalid paired chronology or seat')
            last = count
            ordered[i+count] = row

    digest = hashlib.sha256()
    for move, row in zip(trace, ordered, strict=True):
        if move != row[2] or not 0 <= move < int(row[1]):
            raise ValueError('Paired history disagrees with accepted actions')
        # Restore only the two fields that arena fills after inference.
        data = memoryview(row).cast('B')
        digest.update(len(data).to_bytes(4, 'little'))
        digest.update(data[:4])
        digest.update(UNPICKED)
        digest.update(data[8:])
        digest.update(int(move).to_bytes(4, 'little'))
    if digest.hexdigest() != expected:
        raise ValueError('Paired history disagrees with accepted observations')


def adjust(sequences, trajectories, traces, digests, mode):
    """Validate both arms identically. Only joint subtracts the frozen baseline."""
    if (mode not in ('control', 'joint') or not traces or len(sequences) != 2*len(traces)
            or len(sequences) != len(trajectories) or len(digests) != len(traces)):
        raise ValueError('Expected complete paired actor evidence')
    # Recovery uses subset-local job IDs. Both seat lists have already
    # been restored to the final game order by native_audit.replace_games.
    for j, (trace, digest) in enumerate(zip(traces, digests, strict=True)):
        _verify(sequences[2*j:2*j+2], trajectories[2*j:2*j+2], trace, digest)

    report = dict(mode=mode)
    for side, name in enumerate(SEATS):
        b0, b1, b2 = COEFFICIENTS[side]
        totals = dict(rows=0, decisions=0, prior=0, changed=0, flips=0)
        for j in range(side, len(sequences), 2):
            seq = sequences[j]
            other = sequences[j ^ 1].behavior
            prior = trajectories[j].prior_counts
            active = np.fromiter((int(row[1]) > 1 for row in seq.rows), dtype=bool)
            count = np.asarray(prior, dtype=np.int64)[active]
            own = np.array([step[1] for step in seq.behavior], dtype=np.float64)[active]
            seen = count > 0
            gap = np.zeros_like(own)
            gap[seen] = -np.array([other[i-1][1] for i in count[seen]], dtype=np.float64) - own[seen]
            before = seq.advantages[active]
            after = (before - (b0 + b1*own + b2*gap)).astype(before.dtype)
            if not np.isfinite(after).all():
                raise ValueError('Nonfinite paired adjustment')
            totals['rows'] += len(active)
            totals['decisions'] += len(before)
            totals['prior'] += int(seen.sum())
            if mode == 'joint':
                seq.advantages[active] = after
                totals['changed'] += int((before != after).sum())
                totals['flips'] += int((before*after < 0).sum())
        report[name] = totals
    return report
