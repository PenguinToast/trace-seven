"""Choose the observation used only for Runner mechanics supervision."""
from hashlib import sha256

import numpy as np

from model import CHANGES


def retarget(host, mode):
    """Redirect following-state labels before device staging, once per rollout.

    Both treatments use exactly the same eligible actions. The last two
    voluntary decisions retain next-row supervision, as do forced choices.
    """
    if mode not in ('first', 'second'):
        raise ValueError('Expected first or second voluntary observation')
    info, states = host.info.numpy(), host.states.numpy()
    sizes = np.array([len(s.rows) for s in host.sequences], dtype=np.int64)
    n = len(info)
    if sizes.sum() != n or not n or sizes.min() < 1 or len(states) != n+1:
        raise ValueError('Incomplete seat histories')
    ends = sizes.cumsum()-1
    expected = np.arange(1, n+1)
    expected[ends] = n
    if not np.array_equal(info[:, 5], expected):
        raise ValueError('Expected original next-row targets')
    seat = states[:n, 0]
    if not np.array_equal(seat, np.repeat(seat[ends], sizes)) or not np.isin(seat, (0, 1)).all():
        raise ValueError('Changed seat within a trajectory')
    rows = np.flatnonzero((seat == 1) & (info[:, 3] > 1))
    # A repeated seat can belong to a new deal. Require both successors
    # to be inside the source sequence, even for the shorter treatment.
    same = rows[2:] <= np.repeat(ends, sizes)[rows[:-2]]
    src = rows[:-2][same]
    dst = (rows[1:-1] if mode == 'first' else rows[2:])[same]
    before = info[src, 5]
    different = states[before[:, None], CHANGES] != states[dst[:, None], CHANGES]
    info[src, 5] = dst
    return dict(mode=mode, eligible=len(src), redirected=int((before != dst).sum()),
                changed=int(different.any(axis=1).sum()),
                sha256=sha256(info[:, 5].astype('<i8', copy=False).tobytes()).hexdigest())
