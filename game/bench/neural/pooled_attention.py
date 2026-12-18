"""Benchmark-only reassociation of the two dense board reads.

For each head, q·(Kx+b) = (qK)·x + q·b. Pool the original source
vectors, then apply V and its bias to the pooled results. This changes
floating-point reduction order. The MAC counts cover these products
only, excluding biases, masks, softmax and unchanged projections.
"""
from contextlib import contextmanager, ExitStack
from types import MethodType
from unittest.mock import patch

import torch

from model import Block


def _read(block, x, source, valid):
    n, tokens, width = x.shape
    heads, d = 8, width // 8
    query = block.query(block.norm(x)).view(n, tokens, heads, d)
    key, value = block.kv.weight.view(2, heads, d, width).unbind()
    kb, vb = block.kv.bias.view(2, heads, d).unbind()

    # Flatten query/head pairs so the source is never tiled over heads.
    # Keep the key bias in the graph despite its constant softmax shift.
    lifted = torch.einsum('bthd,hdw->bthw', query, key).flatten(1, 2)
    shift = (query * kb.to(query.dtype)).sum(-1).view(n, tokens * heads, 1)
    scale = d ** -.5
    scores = torch.baddbmm(shift, lifted, source.transpose(1, 2), alpha=scale, beta=scale)
    if valid is not None:
        # A finite sentinel keeps the softmax backward finite for an empty
        # view. Its whole result, including the value bias, is removed below.
        scores.masked_fill_(~valid[:, None], torch.finfo(scores.dtype).min)
    pooled = torch.bmm(scores.softmax(-1), source).view(n, tokens, heads, width)
    result = torch.einsum('bthw,hdw->bthd', pooled, value)
    result = result + vb.to(result.dtype)
    if valid is not None:
        result.masked_fill_(~valid.any(-1)[:, None, None, None], 0)
    x = x + block.out(result.flatten(2))
    return x + block.ff(x)


@contextmanager
def pooled_attention(net):
    """Install on the parent before deepcopy. All copies share just the counters."""
    if (not net.linked or len(net.blocks) != 3 or tuple(net._board_reads) != (0, 2)
            or net.queries.shape != (8, net.width)):
        raise ValueError('Expected a three-block v2 policy with eight latent queries')
    blocks = net.blocks[0], net.blocks[2]
    if (len({id(b) for b in (*net.blocks, net.readout)}) != 4
            or any(type(b) is not Block or 'forward' in vars(b) for b in blocks)):
        raise ValueError('Expected distinct, unmodified board reads')
    stats = dict(calls=0, observations=0, source_rows=0, dense_macs=0, pooled_macs=0)
    active = True

    def forward(self, x, source=None, valid=None, readout_index=None, registered=None, board_kv=None):
        if not active or not self.training or not torch.is_grad_enabled():
            return Block.forward(self, x, source, valid, readout_index, registered, board_kv)
        if (source is None or registered is not None or board_kv is not None or readout_index is not None
                or source.ndim != 3 or not source.size(1) or x.shape != (len(source), 8, source.size(2))
                or valid is not None and (valid.dtype != torch.bool or valid.shape != source.shape[:2])):
            raise ValueError('Expected one dense masked cross-attention source')
        n, rows, width = source.shape
        tokens = x.size(1)
        result = _read(self, x, source, valid)
        stats['calls'] += 1
        stats['observations'] += n
        stats['source_rows'] += n * rows
        stats['dense_macs'] += 2 * n * rows * width * (width + tokens)
        stats['pooled_macs'] += 2 * n * tokens * width * (width + 8 * rows)
        return result

    with ExitStack() as stack:
        for block in blocks:
            stack.enter_context(patch.object(block, 'forward', MethodType(forward, block)))
        try:
            yield stats
        finally:
            active = False
