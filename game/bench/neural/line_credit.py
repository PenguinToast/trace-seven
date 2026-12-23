"""One sampled segment of two Runner turns per independently verified game.

Use only after audit, before the first of two ordinary PPO passes. Never
rewrite behavior, the model inputs or the critic. The paired arms have the
same root and horizon on a common trajectory. No additional games needed.
"""
from hashlib import sha256
from random import Random

from stock_gate import require


ARMS = ('ordinary', 'opening', 'line')


def target(learner, update, deal):
    # Same exogenous round draw as fork_history.target, without importing
    # the shadow simulator into the training worker.
    return 2 + Random(f'E1348/round/{learner!r}/{update}/{deal}').randrange(6)


def labels(cache, arm, learner, update):
    import numpy as np
    import torch

    seqs = cache.sequences
    sizes = np.asarray([len(s.rows) for s in seqs], dtype='<i8')
    n = int(sizes.sum())
    games = len(seqs)//2
    require(arm in ARMS and type(learner) in (int, str) and type(update) is int and update >= 0
            and games and len(seqs) == 2*games and (sizes > 0).all()
            and cache.states.shape == (n+1, 48) and cache.info.shape == (n, 6)
            and cache.targets.shape == (n, 4) and cache.targets.dtype == torch.float32
            and cache.states.dtype == torch.int16 and cache.info.dtype == torch.long
            and cache.states.device == cache.info.device == cache.targets.device
            and not cache.targets.requires_grad, 'Invalid line assignment')
    require(all(s.rows[0][4] == i % 2 and len(s.behavior) == sizes[i]
                and s.result in (-1, 1) and s.result == -seqs[i^1].result
                for i, s in enumerate(seqs)), 'Invalid seat histories')

    # Match plan_features.main_menu. A singleton action or a timing window
    # neither gets a new label nor ends the segment.
    state = cache.states[:n]
    main = ((cache.info[:, 3] > 1) & (state[:, 0] == 1) & (state[:, 1] == 1)
            & (state[:, 3] == 2) & (state[:, 4] == 0) & (state[:, 14] > 0) & (state[:, 24] == 0))
    clock = torch.where(main, state[:, 2], -1).cpu().numpy()
    starts = np.r_[0, sizes.cumsum()]
    actions = np.flatnonzero(clock != -1)
    turns = clock[actions].astype('<i8')
    owners = np.searchsorted(starts, actions, side='right')-1
    require((turns >= 0).all() and (owners % 2 == 1).all()
            and ((owners[1:] != owners[:-1]) | (turns[1:] >= turns[:-1])).all(),
            'Invalid Runner main chronology')

    old = cache.targets[:, 3].cpu().numpy().copy()
    require(np.isfinite(old).all() and np.array_equal(old, np.concatenate([s.advantages for s in seqs])),
            'Stale or repeated actor assignment')
    opening = old.copy()
    line = old.copy()
    schedule = np.array([target(learner, update, i) for i in range(games)], dtype='<i8')
    # Int16 rounds fit in each deal's range even after adding two.
    codes = (owners//2)*65536+turns
    roots = np.searchsorted(codes, np.arange(games)*65536+schedule)
    ends = np.searchsorted(codes, (np.arange(games)+1)*65536)
    segments = []
    terminals = later = following = 0
    for deal in np.flatnonzero(roots < ends):
        i = 2*deal+1
        s = seqs[i]
        root = roots[deal]
        stop = np.searchsorted(codes, codes[root]+2)
        end = -1 if stop == ends[deal] else actions[stop]
        idx = actions[root:stop]
        outcome = s.result if end == -1 else s.behavior[end-starts[i]][1]
        before = np.array([s.behavior[k-starts[i]][1] for k in idx], dtype=np.float64)
        require(-1 <= outcome <= 1 and (np.abs(before) <= 1).all(), 'Invalid signed forecast')
        line[idx] = outcome-before
        opening[idx[0]] = line[idx[0]]
        segments.append((deal, idx[0], end, len(idx)))
        terminals += int(end == -1)
        later += len(idx)-1
        following += int(np.count_nonzero(turns[root:stop] > turns[root]))

    h = sha256(sizes.tobytes())
    h.update(schedule.tobytes())
    h.update(np.asarray(segments, dtype='<i8').tobytes())

    def digest(column):
        copy = h.copy()
        copy.update(column.tobytes())
        return copy.hexdigest()

    columns = dict(ordinary=old, opening=opening, line=line)
    selected = columns[arm]
    cache.targets[:, 3].copy_(torch.from_numpy(selected))
    actual = cache.targets[:, 3].cpu().numpy()
    require(np.array_equal(actual, selected), 'Changed line targets')
    return dict(arm=arm, learner=learner, update=update, games=games, roots=len(segments),
                terminals=terminals, later=later, following=following,
                changed=int(np.count_nonzero(actual != old)), applied_sha256=digest(actual),
                **{k+'_sha256': digest(v) for k, v in columns.items()})
