"""E1140. Group independent readout queries after the recurrent backbone.

The width map is a property of one concrete shuffled batch, including the
ordinary repeated filler at the end of a short sequence. No alternative
schedule, no per-example observation culling, no parameter updates here.
"""
from dataclasses import dataclass
from itertools import combinations

import numpy as np
import torch
from torch.nn import functional as F

from stream_fixture import require


def learn(widths, limit, quantum=32):
    """Choose three rectangles on the fitting batches with one quantum of slack."""
    sizes = np.asarray(widths)
    require(sizes.ndim == 2 and sizes.size and sizes.dtype.kind in 'iu' and 1 <= sizes.min()
            and sizes.max() <= limit and quantum > 0 and sizes.shape[1] % quantum == 0,
            'Invalid menu sample')
    n = sizes.shape[1]
    counts = {a: int((sizes <= a).sum(1).min())//quantum*quantum - quantum for a in range(1, limit)}
    options = []
    for a, b in combinations(counts, 2):
        i, j = counts[a], counts[b]
        if 0 < i < j < n:
            options.append(((i, a), (j-i, b), (n-j, limit)))
    require(options, 'Insufficient menus for three groups')
    return min(options, key=lambda bands: (slots(bands), bands))


def slots(bands):
    return sum(n*w for n, w in bands)


def routing(widths, bands):
    """Return unique row and slot addresses, or None for the ordinary dense path."""
    widths = np.asarray(widths)
    n = sum(g for g, _ in bands)
    limits = [k for _, k in bands]
    limit = limits[-1]
    require(len(bands) == 3 and all(g > 0 for g, _ in bands) and limits == sorted(set(limits))
            and limits[0] > 0 and widths.shape == (n,) and widths.dtype.kind in 'iu'
            and widths.min() >= 1 and widths.max() <= limit, 'Incorrect readout widths')
    order = np.argsort(widths, kind='stable').astype(np.int64, copy=False)
    parts = []
    offset = 0
    for count, size in bands:
        rows = order[offset:offset+count]
        if widths[rows[-1]] > size:
            return None
        parts.append((rows[:, None]*limit + np.arange(size)).ravel())
        offset += count
    return np.concatenate([order, *parts])


@dataclass(frozen=True)
class Packed:
    bands: tuple
    route: torch.Tensor

    @classmethod
    def prepare(cls, widths, bands, device):
        addresses = routing(widths, bands)
        if addresses is None:
            return None
        return cls(bands, torch.as_tensor(addresses, device=device))

    def apply(self, layer, x, z):
        """Equivalent on legal rows of Block.forward(x, z) for final readout only."""
        n, a, d = x.shape
        require(n == sum(g for g, _ in self.bands) and a == self.bands[-1][1]
                and z.shape == (n, 8, d) and d % 8 == 0 and self.route.shape == (n+slots(self.bands),)
                and self.route.device == x.device == z.device and self.route.dtype == torch.int64,
                'Readout geometry changed')
        rows, ids = self.route[:n], self.route[n:]
        moves = x.flatten(0, 1).index_select(0, ids)
        queries = layer.query(layer.norm(moves))
        keys, values = layer.kv(z).index_select(0, rows).chunk(2, -1)

        def heads(t):
            return t.unflatten(-1, (8, d//8)).transpose(1, 2)

        outputs = []
        first = base = 0
        for count, width in self.bands:
            end = first + count*width
            q = queries[first:end].reshape(count, width, d)
            group = slice(base, base + count)
            attn = F.scaled_dot_product_attention(heads(q), heads(keys[group]), heads(values[group]))
            outputs.append(attn.transpose(1, 2).reshape(count*width, d))
            base += count
            first = end
        moves = moves + layer.out(torch.cat(outputs))
        result = moves + layer.ff(moves)
        # No invalid query participates in a legal logit or a chosen effect.
        # Keep the policy head, masks and mechanics gathers in original order.
        full = result.new_zeros((n*a, d))
        full.index_copy_(0, ids, result)
        return full.view(n, a, d)
