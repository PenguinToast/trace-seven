"""E599. Move the short recurrent block to the beginning of PPO pass two.

Keep the same shuffle keys and optimizer boundaries. During this pass only,
the start in a (sequence, start) key names the original block ordinal. The
resident lookup supplies the corresponding end-aligned span and its own
behavior memory. All masking is on the right, even on the first block.
"""
from contextlib import contextmanager
from hashlib import sha256
import re

if __name__ == '__main__':
    from pathlib import Path
    import sys
    sys.path.insert(0, str(Path(__file__).resolve().parent))

from span_parents import PARENTS as SOURCES


SEEDS = {'tiling-a': (863, 863), 'tiling-b': (877, 877)}
TREATMENT = {'tiling-a': 1, 'tiling-b': 0}
PARENTS = {'tiling-a': SOURCES['span-a'], 'tiling-b': SOURCES['span-b']}
LENGTH = 16


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid tiling assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, shifted=TREATMENT[name] == slot)


def verify(record, enabled, observations):
    """Operator-side checks. Compare both hashes on the paired first update."""
    require(type(record) is dict and record.keys() == {
                'shifted', 'observations', 'sequences', 'blocks', 'moved', 'base', 'end', 'applied'}
            and type(enabled) is bool and record['shifted'] is enabled
            and type(observations) is int and record['observations'] == observations
            and all(type(record[k]) is int for k in ('observations', 'sequences', 'blocks', 'moved')),
            'Invalid tiling record')
    n, blocks, moved = (record[k] for k in ('sequences', 'blocks', 'moved'))
    padding = blocks*LENGTH - observations
    require(observations >= n >= 2 and n % 2 == 0 and 0 <= padding <= n*(LENGTH-1)
            and 0 <= moved <= blocks-n and (not moved or padding)
            and all(isinstance(record[k], str) and re.fullmatch('[a-f0-9]{64}', record[k])
                    for k in ('base', 'end', 'applied'))
            and (record['base'] != record['end']) == bool(moved)
            and record['applied'] == record['end' if enabled else 'base'], 'Wrong tiling coverage or digest')


def _prepare(cache, enabled):
    import numpy as np
    import torch

    require(type(enabled) is bool and cache.length == LENGTH and not cache.share_board
            and not cache.bound_links and cache._counts is None and cache.labels is None
            and not getattr(cache, 'shared_registration', 0), 'Expected ordinary dense PPO')
    # The input tables, next-state addresses, targets and credit stay in
    # seat order. Only the block-to-row lookup and block-level data change.
    total = len(cache.info)
    blocks = len(cache.index)
    require(cache.rows.shape == cache.valid.shape == (blocks, LENGTH)
            and len(cache.hidden) == len(cache.shapes) == blocks, 'Invalid resident blocks')
    ordinary, shifted, memories, initial = [], [], [], []
    pos = 0
    for seq in cache.sequences:
        n = len(seq.rows)
        require(n and len(seq.behavior) == n, 'Incomplete seat history')
        slack = -n % LENGTH
        for key in range(0, n, LENGTH):
            require(cache.index.get((id(seq), key)) == len(ordinary), 'Unexpected block order')
            start = key - slack if key else 0
            ordinary.append(pos + key)
            shifted.append(pos + start)
            initial.append(seq.behavior[key][2])
            memories.append(seq.behavior[start][2])
        pos += n
    require(pos == total and len(ordinary) == blocks, 'Wrong resident population')
    old, starts = (np.asarray(data, dtype='<i8') for data in (ordinary, shifted))
    sizes = np.diff(starts, append=total)
    require(sizes.min() >= 1 and sizes.max() <= LENGTH, 'Invalid shifted extents')
    # A partial prefix repeats its last observation in the invalid slots.
    # Never gather across a cut, even to fill a masked position.
    offsets = np.arange(LENGTH)
    rows = starts[:, None] + np.minimum(offsets, sizes[:, None]-1)
    valid = offsets < sizes[:, None]
    widths = np.fromiter(((row[0], row[1]) for seq in cache.sequences for row in seq.rows),
                         dtype=np.dtype(('<i8', 2)), count=total)
    peaks = np.maximum.reduceat(widths, starts)
    shapes = [(int(b), int(a), False, int(n)) for (b, a), n in zip(peaks, sizes, strict=True)]
    hidden = np.stack(memories)
    require(hidden.shape == cache.hidden.shape and hidden.dtype == np.float32 and np.isfinite(hidden).all(),
            'Wrong boundary memory')

    def digest(begin, memory):
        # Partition lengths bind the final block too. The existing behavior
        # digest independently binds every original row, memory and target.
        h = sha256(np.array([len(s.rows) for s in cache.sequences], dtype='<i8').tobytes())
        h.update(np.diff(begin, append=total).astype('<i8').tobytes())
        h.update(memory.astype('<f4', copy=False).tobytes())
        return h.hexdigest()

    base, end = digest(old, np.stack(initial)), digest(starts, hidden)
    record = dict(shifted=enabled, observations=total, sequences=len(cache.sequences), blocks=blocks,
                  moved=int(np.count_nonzero(starts != old)), base=base, end=end, applied=end if enabled else base)
    verify(record, enabled, total)
    tensors = tuple(torch.from_numpy(x).to(cache.device) for x in (rows, valid, hidden))
    return record, (*tensors, shapes)


@contextmanager
def second_pass(resident, enabled):
    """Stage both arms identically. Keep the same object for ordered PPO checks."""
    record, alternative = _prepare(resident, enabled)
    original = resident.rows, resident.valid, resident.hidden, resident.shapes
    try:
        if enabled:
            resident.rows, resident.valid, resident.hidden, resident.shapes = alternative
        yield record
    finally:
        resident.rows, resident.valid, resident.hidden, resident.shapes = original


def exposure(folder):
    """Count potential backpropagation paths on authenticated E510/E516 histories."""
    import numpy as np
    import phase_signal as phase

    def measure(rows, side):
        seat = rows[rows[:, 1] == side]
        i = np.arange(len(seat))
        prefix = len(seat) % LENGTH or LENGTH
        active = seat[:, 2] > 1
        old = i % LENGTH
        new = np.where(i < prefix, i, (i-prefix) % LENGTH)
        boundary = active & (i > 0) & (old == 0)
        base = active & (old >= LENGTH//2)
        both = active & (np.maximum(old, new) >= LENGTH//2)
        choices = seat[active]
        advantages = phase.advantage(choices[:, 5], choices[0, 4]).astype(np.float32).astype(float)
        energy = (advantages * (1-choices[:, 6]))**2
        return np.array([active.sum(), base.sum(), both.sum(), boundary.sum(), (boundary & (new > 0)).sum(),
                         energy.sum(), energy[base[active]].sum(), energy[both[active]].sum()])

    result = {}
    for name, jobs in [('E510', phase.ORDERED), ('E516', phase.SOURCES['cloud-curve-e398'])]:
        result[name] = phase.load(folder, jobs, measure=measure).sum((0, 1))
    result['pooled'] = result['E510'] + result['E516']
    return {key: {side: dict(choices=int(n), base=int(b), both=int(d), cuts=int(c), restored=int(r),
                             base_energy=e0/e, both_energy=e1/e)
                  for side, (n, b, d, c, r, e, e0, e1) in zip(phase.SIDES, seats, strict=True)}
            for key, seats in result.items()}


if __name__ == '__main__':
    import argparse
    import json
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(exposure(parser.parse_args().folder), indent=2, allow_nan=False))
