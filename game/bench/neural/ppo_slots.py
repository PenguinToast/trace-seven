"""E1128. Fixed source addresses for an encoder_graph.Batch across PPO updates.

Bench only. The caller owns one slot per learner, follows stream order and
routes live IDs with the original Plan on the current layout. Fresh staging
and eager tails remain independent. Never retain a source layout or sequence.
"""
from types import SimpleNamespace

import torch

from encoder_graph import CAPACITIES
from encoder_pack import Layout
from resident import Resident
from stream_fixture import require


# Maxima of the first 32 warm A updates plus ten percent per field (E1126).
BOUNDS = (244153, 15719, 1955198, 475747, 800756, 1209509)


def schema(fields):
    """Exact dynamic table shapes and dtypes from streaming_resident."""
    n, g, p, a, e, m = fields
    require(all(type(x) is int for x in fields) and 0 < g <= n <= 16*g
            and g <= p and g <= a <= m and n <= m and e >= 0, 'Invalid table bounds')
    return {
        'targets': ((n, 4), torch.float32), 'info': ((n, 6), torch.int64),
        'states': ((n+1, 48), torch.int16), 'rows': ((g, 16), torch.int64),
        'hidden': ((g, 192), torch.float32), 'valid': ((g, 16), torch.bool),
        'board': ((1+n+p, 32), torch.int16), 'actions': ((1+m, 36), torch.int16),
        'prior': ((g, 16), torch.int32), 'back': ((1+m,), torch.int32),
        'starts': ((g, 3), torch.int64), 'width': ((g, 3), torch.int32),
        'pieces': ((1+p, 2), torch.int32), 'options': ((1+a, 4), torch.int32),
        'links': ((1+e, 3), torch.int32),
    }


def sizes(layout):
    c = layout.cache
    return (len(c.targets), len(c.index), *layout.counts, len(c.actions)-1)


class _Gather(SimpleNamespace):
    _gather = Resident._gather


class Slots:
    """Only tensors read by Batch.gather and Batch.forward during replay."""

    select = Layout.select

    def __init__(self, device, bounds=BOUNDS):
        self.bounds = tuple(bounds)
        self.storage = {key: torch.empty(shape, dtype=dtype, device=device)
                        for key, (shape, dtype) in schema(self.bounds).items()}
        # Only column zero of the board enters the dense loss. Preserve
        # eligibility checks against the *live* cache.apos outside replay.
        self.columns = torch.arange(max(max(s[:3]) for s in CAPACITIES), device=device)
        self.bits = 1 << torch.arange(16, dtype=torch.int32, device=device)
        self.cache = _Gather(length=16, bpos=self.columns[:1],
                             apos=self.columns[:max(s[3] for s in CAPACITIES)])
        for k in ('targets', 'info', 'states', 'rows', 'hidden', 'valid', 'board', 'actions'):
            setattr(self.cache, k, self.storage[k])
        for k in ('prior', 'back', 'starts', 'width'):
            setattr(self, k, self.storage[k])
        self.tables = [self.storage[k] for k in ('pieces', 'options', 'links')]

    @torch.no_grad()
    def fill(self, layout):
        """Copy a trusted, independently staged update. False means use the fresh plan."""
        c = layout.cache
        require(c.length == 16 and c.labels is None and not c.bound_links and not c.share_board,
                'Expected ordinary grouped histories')
        fields = sizes(layout)
        expected = schema(fields)
        if any(x > y for x, y in zip(fields, self.bounds, strict=True)):
            return False
        src = dict(zip(('pieces', 'options', 'links'), layout.tables, strict=True))
        for key, (shape, dtype) in expected.items():
            if key not in src:
                src[key] = getattr(layout if key in ('prior', 'back', 'starts', 'width') else c, key)
            t = src[key]
            require(t.shape == shape and t.dtype == dtype and t.device == self.columns.device
                    and t.is_contiguous() and not t.requires_grad, 'Unexpected source ' + key)
        # Resident tests after < len(states)-1. A CUDA graph captures that
        # size as a literal. Shorter rollouts must use the fixed last slot,
        # including the last step of every seat, even in a partial history.
        n, cap = fields[0], self.bounds[0]
        after = c.info[:, 5]
        require(bool(((after >= 0) & (after <= n)).all()), 'Invalid next-state index')
        for key, t in src.items():
            self.storage[key][:len(t)].copy_(t)
        if n != cap:
            self.cache.states[cap].copy_(c.states[n])
            self.cache.info[:n, 5].masked_fill_(after == n, cap)
        return True
