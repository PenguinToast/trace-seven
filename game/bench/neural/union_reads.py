"""Learner-only cross reads over repeated board pieces and legal moves.

Leave the dense feature encoder, move pointers, GRU, policy readout and both
losses alone. One representative per distinct occurrence in a seat's group
receives the summed gradient of the steps which used it. The mask of each
query permits exactly the multiset of sources visible at that step.
"""
from contextlib import ExitStack, contextmanager
from functools import partial
from unittest.mock import patch

import numpy as np
import torch
from torch.nn import functional as F

from stream_fixture import require


class Layout:
    """Build once on the host before shuffling. Materialize only the chosen batch."""
    def __init__(self, cache, size, library):
        from union_pack import build
        require(cache.length == 16 and size in (8, 16) and cache.device.type == 'cpu'
                and cache.labels is None and not cache.share_board and not cache.bound_links
                and not getattr(cache, 'shared_registration', 0) and cache._counts is None,
                'Expected ordinary CPU staging for compact PPO')
        self.size = size
        self.index = cache.index
        self.shapes = cache.shapes
        self.entries, self.offsets = build(cache.board.numpy(), cache.actions.numpy(),
                                           cache.info.numpy(), cache.rows.numpy(), size, library)
        self.width = np.diff(self.offsets)
        self.groups = np.arange(16//size)
        self.bits = 1 << np.arange(size, dtype=np.int32)

    def gather(self, blocks, device):
        ids = np.array([self.index[id(s), start] for s, start in blocks], dtype=np.int64)
        b, a, _, _ = map(max, zip(*(self.shapes[i] for i in ids)))
        groups = (ids[:, None]*len(self.groups) + self.groups).ravel()
        widths = self.width[groups]
        columns = np.arange(widths.max())
        pad = columns >= widths[:, None]
        position = np.where(pad, 0, self.offsets[groups, None] + columns)
        step, slot, bits = np.moveaxis(self.entries[position], 2, 0)
        # First occurrence in this group. Negative slots address local moves.
        local = np.where(slot >= 0, slot, b-1-slot)
        raw = ((np.arange(len(groups))[:, None] * self.size + step)*(b+a) + local)
        raw[pad] = 0
        bits[pad] = 0
        index = torch.from_numpy(raw.ravel()).to(device)
        mask = torch.from_numpy((bits[:, None] & self.bits[:, None]) != 0).to(device)
        return index, mask, b+a


def attend(x, source, allowed, mask, block):
    """Run one shared K/V projection. A false slot contributes neither value nor gradient."""
    groups, steps, width = mask.shape
    queries = x.size(1)
    q = block.query(block.norm(x)).view(groups, steps*queries, 8, -1).transpose(1, 2)
    k, v = block.kv(source).view(groups, width, 2, 8, -1).unbind(2)
    result = F.scaled_dot_product_attention(q, k.transpose(1, 2), v.transpose(1, 2), allowed)
    return block.out(result.transpose(1, 2).reshape_as(x))


@contextmanager
def grouped(net, selection):
    """Install only for a single PPO minibatch, without touching the saved model."""
    require(net.training and torch.is_grad_enabled() and net.spec['profile'] == 'manual-compact-9-pass'
            and net.config == dict(width=192, depth=3, mechanics=True)
            and tuple(net._board_reads) == (0, 2) and not net._pack_moves,
            'Expected the E428 architecture and unmodified training menus')
    index, mask, slots = selection
    groups, steps, width = mask.shape
    queries = len(net.queries)
    allowed = mask.repeat_interleave(queries, dim=1).unsqueeze(1)
    order = iter(net._board_reads)
    original = reduced = None

    def read(i, x, source, valid, *, registered=None, board_kv=None):
        nonlocal original, reduced
        require(i == next(order, None) and registered is None and board_kv is None
                and x.shape == (groups*steps, queries, net.width)
                and tuple(valid.shape) == (groups*steps, slots)
                and source.shape == (groups*steps, slots, net.width),
                'Incompatible dense cross read')
        if original is None:
            original = source
            reduced = source.flatten(0, 1).index_select(0, index).view(groups, width, net.width)
        require(source is original, 'The two reads must use the same dense source')
        block = net.blocks[i]
        x = x + attend(x, reduced, allowed, mask, block)
        return x + block.ff(x)

    with ExitStack() as stack:
        for i in net._board_reads:
            stack.enter_context(patch.object(net.blocks[i], 'forward', partial(read, i)))
        yield
        require(next(order, None) is None, 'Missing cross read')
