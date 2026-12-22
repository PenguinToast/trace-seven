"""E1278. Propagate Runner gradients across complete bundles of up to 64 rows.

Use the pinned E1259 block packer, GRU cell, forward links and graph checks.
Both arms start with the same actor memory at every independent bundle.
Only Short detaches at internal 16-row boundaries. Neither arm detaches at a
change of public round. Corp always uses independent 16-row blocks.
"""
from hashlib import sha256
from unittest.mock import patch

import stitch_memory as prior
from stitch_memory import pack, recurrent
from stock_gate import require


def masks(state, join, enabled):
    """Leave forward resets to recurrent(), including the padded last quartet."""
    import torch
    require(type(enabled) is bool and len(state) == 16 * len(join), 'Unexpected unroll mask shape')
    first = (torch.arange(16, device=join.device) == 0)[None, :]
    return first & (torch.zeros_like(join) if enabled else join)[:, None]


def reach(cache):
    """Count E1255 spans once on unpadded, audited ordinary game rows.

    The partition offset is relative to the start of this game's Runner
    sequence. Forced and non-main rows take up space in the partition but
    cannot be endpoints. This measures possible paths, not gradient sizes.
    """
    import numpy as np
    import torch
    sizes = np.fromiter((len(seq.rows) for seq in cache.sequences), dtype='<i8')
    require(len(sizes) in (4, 864) and (sizes > 0).all(), 'Unexpected unroll seat histories')
    games = 2 if len(sizes) == 4 else 430
    n = int(sizes.sum())
    require(cache.states.shape == (n + 1, 48) and cache.info.shape == (n, 6)
            and cache.states.dtype == torch.int16 and cache.info.dtype == torch.long
            and cache.states.device == cache.info.device, 'Changed unroll cache layout')
    sizes = sizes[:2 * games]
    ends = sizes.cumsum()
    limit = int(ends[-1])
    state, width = cache.states[:limit], cache.info[:limit, 3]
    # Match plan_features.main_menu in the isolated E859 worker. Copy only a
    # typed round or a sentinel per real observation, with a single sync.
    main = ((width > 1) & (state[:, 0] == 1) & (state[:, 1] == 1) & (state[:, 3] == 2)
            & (state[:, 4] == 0) & (state[:, 14] > 0) & (state[:, 24] == 0))
    clock = torch.where(main, state[:, 2], -1).cpu().numpy()
    where = np.flatnonzero(clock >= 0)
    seat = np.searchsorted(ends, where, side='right')
    require((seat % 2 == 1).all(), 'Non-Runner main event')
    local = where - ends[seat - 1]
    turns = clock[where]
    events = np.stack((seat // 2, local, turns), axis=1).astype('<i8')
    digest = sha256(sizes.tobytes())
    digest.update(events.tobytes())
    new_game = seat[1:] != seat[:-1]
    require((new_game | (turns[1:] >= turns[:-1])).all(), 'Reversed public round')
    # The previous round may contain only one main choice. A gap in calendar
    # rounds or the start of a different game invalidates a two-round span.
    boundaries = np.flatnonzero(new_game | (turns[1:] != turns[:-1])) + 1
    first = np.r_[0, boundaries] if len(where) else where
    last = np.r_[boundaries, len(where)] - 1 if len(where) else where
    several = last > first
    prev, curr = first[:-1], first[1:]
    adjacent = several[1:] & (seat[prev] == seat[curr]) & (turns[prev] + 1 == turns[curr])

    def fits(a, b, size):
        return int(np.count_nonzero(local[a] // size == local[b] // size))

    one = first[several], last[several]
    two = prev[adjacent], last[1:][adjacent]
    return dict(games=games, main=len(where), rounds=len(one[0]),
                same16=fits(*one, 16), same64=fits(*one, 64), pairs=len(two[0]),
                pair16=fits(*two, 16), pair64=fits(*two, 64), sha256=digest.hexdigest())


class Layout(prior.Layout):
    def __init__(self, cache, sequences, enabled):
        super().__init__(cache, sequences, enabled)
        self.reach = reach(cache)

    def stats(self, calls):
        result = super().stats(calls)
        if self.enabled:
            result['cuts'] = 0
        return result


class Passes(prior.Passes):
    def run(self, *args, **kwargs):
        # The isolated PPO worker owns both graph capture and tail calls.
        # Preserve the original graph routing checks and restore the binding.
        with patch.object(prior, 'masks', masks):
            return super().run(*args, **kwargs)
