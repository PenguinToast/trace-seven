"""E737. Training-only history critic for the actor's voluntary decision clock.

Invoke after independent audit and repairs, before any PPO staging. The
policy never receives the opposing history or the training-only forecast.
"""
from hashlib import sha256

import numpy as np

from paired_actor import SEATS, _verify


WIDTH = 484
TAIL = .8


def _history(seq):
    """State, pre-action GRU and raw value for one seat. Final row is missing."""
    n = len(seq.rows)
    observations = np.empty((n+1, 241), dtype=np.float32)
    observations[-1] = 0
    state = np.asarray([r[4:52] for r in seq.rows], dtype=np.float32)
    hidden = np.asarray([step[2] for step in seq.behavior], dtype=np.float32)
    if state.shape != (n, 48) or hidden.shape != (n, 192):
        raise ValueError('Expected 48 state words and 192 pre-action memory units')
    observations[:-1, :48] = state
    observations[:-1, 48:240] = hidden
    observations[:-1, 240] = [step[1] for step in seq.behavior]
    if not np.isfinite(observations).all() or (abs(observations[:, 240]) > 1.).any():
        raise ValueError('Invalid history or value')
    return observations


def _batch(sequences, trajectories, traces, digests):
    if (not traces or len(sequences) != 2*len(traces) or len(sequences) != len(trajectories)
            or len(digests) != len(traces) or len({id(s) for s in sequences}) != len(sequences)):
        raise ValueError('Missing or repeated paired histories')
    active = []
    for j, (trace, digest) in enumerate(zip(traces, digests, strict=True)):
        pair = sequences[2*j:2*j+2]
        # Subset-local job IDs can repeat after a repair. Bind the final
        # interleaving to the accepted ordered observations and choices.
        _verify(pair, trajectories[2*j:2*j+2], trace, digest)
        for seq in pair:
            n = len(seq.rows)
            if (seq.result not in (-1, 1) or seq.rows[-1][3] != seq.result
                    or getattr(seq, 'value_weights', None) is not None
                    or not all(isinstance(x, np.ndarray) and x.dtype == np.float32 and x.shape == (n,)
                               and np.isfinite(x).all() for x in (seq.returns, seq.advantages))):
                raise ValueError('Expected complete ordinary actor and critic credit')
            active.append(np.fromiter((r[1] > 1 for r in seq.rows), dtype=bool, count=n))

    size = sum(np.count_nonzero(mask) for mask in active)
    features = np.empty((size, WIDTH), dtype=np.float32)
    results = np.empty(size, dtype=np.float32)
    pos = 0
    for start in range(0, len(sequences), 2):
        # Only one game's temporary seat tables are live. Index -1 is the
        # zero sentinel in both tables, never the final opposing observation.
        tables = [_history(s) for s in sequences[start:start+2]]
        counts = [np.asarray([*t.prior_counts, 0], dtype=np.int32)
                  for t in trajectories[start:start+2]]
        for side in (0, 1):
            indices = np.flatnonzero(active[start+side])
            dest = slice(pos, pos+len(indices))
            prior = counts[side][indices]
            other = 1-side
            features[dest, :241] = tables[side][indices]
            features[dest, 241:482] = tables[other][prior-1]
            features[dest, 482] = prior > 0
            # Global positions i+c and (c-1)+opposing_prior[c-1]. Forced
            # observations count in the age, including on the acting seat.
            age = indices + 1 - counts[other][prior-1]
            features[dest, 483] = np.where(prior > 0, age, 0)
            results[dest] = sequences[start+side].result
            pos += len(indices)
    return features, results, active


def adjust(sequences, trajectories, traces, digests, critic):
    """Replace voluntary actor credit only, after a single whole-batch forecast."""
    features, results, active = _batch(sequences, trajectories, traces, digests)
    values = features[:, 240].copy()
    seen = features[:, 482].astype(bool)
    baseline, metrics = critic.step(features=features, values=values.copy(), results=results)
    del features
    if (not isinstance(baseline, np.ndarray) or baseline.dtype != np.float32
            or baseline.shape != values.shape or not np.isfinite(baseline).all()
            or not isinstance(metrics, dict)):
        raise ValueError('Invalid training-only history forecast')

    standard, replacements = [], []
    totals = {seat: dict(rows=0, voluntary=0, active_games=0, prior=0, changed=0, flips=0,
                         base_squared=0., shifted_squared=0., delta_squared=0.)
              for seat in SEATS}
    hashes = {seat: (sha256(), sha256()) for seat in SEATS}
    pos = 0
    for i, (seq, use) in enumerate(zip(sequences, active, strict=True)):
        side = SEATS[i % 2]
        n = int(np.count_nonzero(use))
        dest = slice(pos, pos+n)
        b = baseline[dest]
        shifted = seq.advantages.copy()
        if not np.array_equal(b, values[dest]):
            # Match learning.credit's Python float recursion and round only
            # the stored advantages. A forced observation consumes no tick.
            target = seq.result
            for k, j in enumerate(np.flatnonzero(use)[::-1], 1):
                old = float(b[-k])
                advantage = target - old
                shifted[j] = advantage
                target = old + TAIL*advantage
            same = shifted == seq.advantages
            shifted[same] = seq.advantages[same]
        standard.append(seq.advantages)
        replacements.append(shifted)
        base, new = seq.advantages[use].astype(float), shifted[use].astype(float)
        delta = new - base
        sums = totals[side]
        sums['rows'] += len(use)
        sums['voluntary'] += n
        sums['active_games'] += int(n > 0)
        sums['prior'] += int(np.count_nonzero(seen[dest]))
        sums['changed'] += int(np.count_nonzero(delta))
        sums['flips'] += int(np.count_nonzero(base * new < 0))
        sums['base_squared'] += float(base @ base)
        sums['shifted_squared'] += float(new @ new)
        sums['delta_squared'] += float(delta @ delta)
        header = np.asarray([i//2, i%2, len(use)], dtype='<i4')
        for digest, array in zip(hashes[side], (seq.advantages, shifted), strict=True):
            digest.update(header)
            digest.update(use)
            digest.update(np.asarray(array, dtype='<f4', order='C'))
        pos += n
    for side, (before, after) in hashes.items():
        totals[side].update(base_sha256=before.hexdigest(), shifted_sha256=after.hexdigest())
    for seq, new in zip(sequences, replacements, strict=True):
        seq.advantages = new
    return standard, dict(games=len(traces), tail_lambda=TAIL, critic=metrics, **totals)
