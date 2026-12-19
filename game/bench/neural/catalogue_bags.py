"""E388. Group FP32 catalogue gradients in source order, on the training device.

This experiment uses the E349 padded catalogue. Rows after the last
real print are *detached* dummy rows. Design zero is a real destination.
No CPU count, dynamic compaction or gradient-sized reorder is required.
"""
from contextlib import contextmanager
from hashlib import sha256
from unittest.mock import patch

import torch
from torch.nn import functional as F


MODEL = '3a35a1fe6342e048f2f0cd096b1a0b58b257a78201667b35e8f58e30563677dd'
BITS = 18
STRIDE = 1 << BITS


def inject(data):
    old = b'                return padded[index.masked_fill_(invalid, len(padded))]'
    if sha256(data).hexdigest() != MODEL or data.count(old) != 1:
        raise ValueError('Expected original E349 catalogue')
    return data.replace(old, b"""                index.masked_fill_(invalid, len(padded))
                bags = getattr(self, '_catalogue_bags', None)
                if bags is not None:
                    return bags(padded, index, table.size(-1))
                return padded[index]""")


def layout(index, count):
    # The forward table read has already checked every ID. Keep the
    # ordinal in low bits so even an unstable sort preserves encounter
    # order within each design. Keep duplicate tail rows and every dummy.
    if not 0 < index.numel() <= STRIDE or not 0 < count < 1 << (31 - BITS):
        raise ValueError('Catalogue reverse index would overflow')
    device = index.device
    positions = torch.arange(index.numel(), device=device, dtype=torch.int32)
    packed = torch.add(positions, index.reshape(-1).int(), alpha=STRIDE)
    keys = torch.sort(packed).values
    boundaries = torch.arange(count + 1, device=device, dtype=torch.int32) * STRIDE
    offsets = torch.searchsorted(keys, boundaries, out_int32=True)
    return keys.bitwise_and_(STRIDE - 1), offsets


class _Lookup(torch.autograd.Function):
    @staticmethod
    def forward(ctx, table, index, counts):
        ctx.save_for_backward(index)
        ctx.count = len(table)
        ctx.counts = counts
        return table.index_select(0, index.reshape(-1)).view(*index.shape, table.size(1))

    @staticmethod
    def backward(ctx, grad):
        index, = ctx.saved_tensors
        order, offsets = layout(index, ctx.count)
        # Here the rows of the embedding table are the *original*
        # derivatives. No expanded copy in sorted order is needed.
        with torch.autocast(grad.device.type, enabled=False):
            out = F.embedding_bag(order, grad.flatten(0, 1), offsets,
                                  mode='sum', include_last_offset=True)
        if ctx.counts is not None:
            ctx.counts['backward'] += 1
        return out, None, None


def lookup(table, index, counts=None):
    if (table.ndim != 2 or table.dtype != torch.float32 or table.device.type not in ('cpu', 'cuda')
            or index.device != table.device or index.dtype != torch.long or index.ndim != 2
            or not 0 < len(table) < 1 << (31 - BITS) or not 0 < index.numel() <= STRIDE):
        raise ValueError('Expected an FP32 catalogue and bounded matrix of long IDs')
    # index_select preserves bounds checks and disallows negative IDs.
    return _Lookup.apply(table, index, counts)


@contextmanager
def catalogue_reads(net):
    if (not net.training or not net.linked or net._index_mode != 'padding' or net._pack_moves
            or hasattr(net, '_catalogue_bags') or hasattr(net, '_menu_pair')):
        raise ValueError('Expected the unmodified E349 dense padded learner')
    counts = dict(forward=0, backward=0, board=0, actions=0)
    # E349 records one board/menu pair per minibatch.
    order = 32

    def read(table, index, fields):
        nonlocal order
        if fields != order:
            raise ValueError('Unexpected board or menu layout')
        order = 36 if fields == 32 else 32
        counts['forward'] += 1
        counts['board' if fields == 32 else 'actions'] += index.numel()
        return lookup(table, index, counts)

    with patch.object(net, '_catalogue_bags', read, create=True):
        yield counts
        if order != 32 or not counts['forward'] or counts['forward'] != counts['backward']:
            raise ValueError('Missing ordered catalogue reads or gradient reductions')
        counts['forward'] //= 2
        counts['backward'] //= 2
