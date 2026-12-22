"""E1272. A training-only target for ordering later Runner choices.

Use the logged voluntary main choices of ordinary games, never outcomes.
Every first main row participates, even if its suffix is empty. Compare
only rounds with identical opening kinds and identical later kind counts.
"""
from collections import defaultdict
from hashlib import sha256

import numpy as np


KINDS = 128


def windows(events):
    """Events are unpadded row ID, game, public round and chosen action kind."""
    if (not isinstance(events, np.ndarray) or events.dtype != np.int64 or events.ndim != 2
            or events.shape[1] != 4 or np.any(events < 0) or np.any(events > 2**31-1)):
        raise ValueError('Expected nonnegative chronological int64 events')
    row, game, turn, kind = events.T
    same = game[1:] == game[:-1]
    if (np.any(np.diff(row) <= 0) or np.any(np.diff(game) < 0) or np.any(np.diff(turn)[same] < 0)
            or np.any(kind == 0) or np.any(kind >= KINDS)):
        raise ValueError('Invalid Runner event order or action kind')
    starts = np.r_[0, np.flatnonzero(~same | (turn[1:] != turn[:-1]))+1] if len(row) else row.copy()
    groups = defaultdict(list)
    for i, (a, b) in enumerate(zip(starts, np.r_[starts[1:], len(row)])):
        # Sorting preserves repetitions. The opening is a separate condition.
        groups[(int(kind[a]), tuple(sorted(kind[a+1:b].tolist())))].append(i)
    return starts, groups


def labels(events):
    """Center E1266's order vector inside each class in a single rollout.

    The integer ramp before normalization makes identical suffixes exactly
    zero after centering, including longer suffixes with repeated actions.
    Inputs come from one verified training batch or one offline split only.
    """
    starts, groups = windows(events)
    row, _, _, kind = events.T
    n = len(starts)
    first = row[starts]
    length = np.diff(np.r_[starts, len(row)])-1
    group = np.repeat(np.arange(n), length+1)
    position = np.arange(len(row))-starts[group]-1
    later = position >= 0
    ramp = np.zeros((n, KINDS), dtype=np.int64)
    np.add.at(ramp, (group[later], kind[later]), length[group[later]]-1-2*position[later])
    delta = np.zeros_like(ramp, dtype=np.float32)
    matched = varying = 0
    for (_, suffix), ids in groups.items():
        size = len(suffix)
        if len(ids) < 2 or size < 2 or suffix[0] == suffix[-1]:
            continue
        matched += len(ids)
        values = ramp[ids]
        if not (values != values[0]).any():
            continue
        varying += 1
        norm = (size*(size-1)*(size+1)/3.)**.5
        delta[ids] = (values-values.mean(0))/norm

    # The order of firsts and the sorted multiset for each group are
    # determined by the input. Include the output bytes in the commitment.
    proof = sha256(b'E1272/first-main/v1')
    for arr, dtype in ((events, '<i8'), (first, '<i8'), (delta, '<f4')):
        proof.update(len(arr).to_bytes(8, 'little'))
        proof.update(arr.astype(dtype, copy=False).tobytes())
    stats = dict(events=len(row), roots=n, multiple=int((length >= 2).sum()),
                 matched=matched, classes=len(groups), varying=varying,
                 nonzero=int(np.any(delta != 0, axis=1).sum()), sha256=proof.hexdigest())
    return first, delta, stats
