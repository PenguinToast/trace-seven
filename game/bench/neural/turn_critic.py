"""E1245. Move critic bootstrap weight to turn landmarks on accepted Runner tapes.

Use only voluntary decisions from one game, in order. A landmark is the
first voluntary Runner main menu of a turn. A block starts there and ends
immediately before the next landmark or at game end. A turn without a
landmark creates no cut. A skipped turn adds no time.

The target at i never includes a value at or before i. Retain ordinary
per-choice weights up to the first landmark strictly after i. In each
subsequent block put the whole block's weight on its first forecast.
Thus a block [b, e) contributes

    .95**(b-i-1) * (1 - .95**(e-b)) * values[b].

Both targets put .95**(n-i-1) on the signed terminal outcome. In particular
the row at a landmark uses the ordinary remainder of its own block.
"""

import numpy as np


DECAY = .95


def estimate(values, turn, main, outcome):
    """Return (ordinary, candidate) float64 value targets for one voluntary tape.

    Supply frozen pre-action values in [-1, 1], nondecreasing turn numbers
    (zero allowed for setup), main-menu flags and a Runner result of ±1.
    Filter out forced observations before calling. No chosen actions enter.
    """
    values, turn, main, outcome = map(np.asarray, (values, turn, main, outcome))
    if (values.ndim != 1 or turn.shape != values.shape or main.shape != values.shape
            or values.dtype.kind not in 'fiu' or not np.isfinite(values).all()
            or np.any(values < -1) or np.any(values > 1)):
        raise ValueError('Expected aligned vectors and finite signed values')
    if (outcome.ndim != 0 or outcome.dtype.kind not in 'fiu' or outcome not in (-1, 1)):
        raise ValueError('Expected a signed terminal outcome')
    n = len(values)
    if n and (turn.dtype.kind not in 'iu' or turn[0] < 0 or np.any(turn[1:] < turn[:-1])
              or main.dtype.kind not in 'biu' or np.any((main != 0) & (main != 1))):
        raise ValueError('Expected chronological turns and main-menu flags')

    landmarks = np.zeros(n, dtype=bool)
    choices = np.flatnonzero(main)
    if len(choices):
        landmarks[choices[0]] = True
        landmarks[choices[1:]] = turn[choices[1:]] != turn[choices[:-1]]

    ordinary, candidate = np.empty(n, dtype=np.float64), np.empty(n, dtype=np.float64)
    baseline = partial = edge = float(outcome)
    end = n
    for i in range(n-1, -1, -1):
        ordinary[i], candidate[i] = baseline, partial
        v = float(values[i])
        # Match learning.credit's order of operations before its float32 cast.
        baseline = v + DECAY * (baseline - v)
        if landmarks[i]:
            # Only earlier decisions see this whole block. Replace its partial
            # sum, leaving the already completed blocks to the right intact.
            edge = v + DECAY ** (end-i) * (edge - v)
            end, partial = i, edge
        else:
            partial = v + DECAY * (partial - v)
    return ordinary, candidate
