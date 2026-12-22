"""E1252. Test a two-click interaction in ordinary CPU PPO replay.

Only the backward logit derivative changes. Keep the reported PPO
objective, policies, KL term and critic targets in their original form.
The shuffled negative control deliberately permits mismatches across
Runner games and turns. It never substitutes observations or seat state.
"""
import random

import numpy as np
import torch

from dual_report import require
from plan_features import main_menu


def pairs(blocks, length=16):
    """Adjacent voluntary Runner main choices within one round and GRU block.

    Return indices in the padded, block-major learning.update layout.
    Intervening prompts advance the recurrent model but add no pair endpoint.
    """
    require(type(length) is int and length > 0, 'Invalid recurrent length')
    edges = []
    for k, (seq, start) in enumerate(blocks):
        require(0 <= start < len(seq.rows), 'Invalid block offset')
        rows = np.stack([row[:52] for row in seq.rows[start:start+length]])
        require(rows.shape[1] == 52 and np.all(rows[:,1] > 0)
                and rows[0,4] in (0,1) and np.all(rows[:,4] == rows[0,4])
                and np.all(rows[1:,6] >= rows[:-1,6]), 'Invalid seat history')
        if rows[0,4] == 0:
            continue
        main = np.flatnonzero((rows[:,1] > 1) & main_menu(rows[:,4:52])).tolist()
        edges.extend((k*length+i, k*length+j) for i,j in zip(main, main[1:])
                     if rows[i,6] == rows[j,6])
    return edges


def shuffle(edges, seed):
    """Derange second endpoints while keeping each marginal exactly once.

    A singleton or two edges of a three-click chain have no legal
    derangement. Reject instead of silently retaining real pairs.
    """
    if not edges:
        return []
    first, second = zip(*edges)
    require(len(set(first)) == len(set(second)) == len(edges)
            and all(i < j for i,j in edges), 'Expected distinct forward edges')
    rng = random.Random(seed)
    order = list(second)
    for _ in range(128):
        rng.shuffle(order)
        if all(k != i and k != j for (i,j),k in zip(edges, order)):
            return list(zip(first, order))
    # For three or more adjacent edges in block order, one cyclic
    # shift works even when consecutive edges share a middle click.
    ordered = sorted(edges)
    mapping = {i:k for (i,_),(_,k) in zip(ordered, ordered[1:]+ordered[:1])}
    require(all(mapping[i] not in (i,j) for i,j in edges), 'No valid click derangement')
    return [(i,mapping[i]) for i in first]


def hook(blocks, edges, stats, length=16):
    """Add the gradient of -sum(d_i d_j A_j)/N to the actual logit gradient.

    N counts every voluntary choice of either seat, excluding padding.
    Diagnostics are pre-optimizer, pre-gradient-clip norms and dot product
    at the logits with the same loss normalization. Use a fresh dict per call.
    """
    require(not stats and blocks, 'Expected fresh stats and nonempty blocks')
    allowed = pairs(blocks, length)
    for side in (0,1):
        indices = {edge[side] for edge in edges}
        require(len(indices) == len(edges) and indices <= {edge[side] for edge in allowed},
                'Wrong click endpoints')
    require(all(i != j for i,j in edges), 'Self-paired click')
    choices = sum(int(row[1] > 1) for seq,start in blocks for row in seq.rows[start:start+length])
    nodes = sorted({k for edge in edges for k in edge})
    records = []
    for k in nodes:
        seq, start = blocks[k//length]
        step = start+k%length
        row = seq.rows[step]
        require(0 <= row[2] < row[1], 'Invalid action')
        records.append((int(row[1]), int(row[2]), float(seq.behavior[step][0]), float(seq.advantages[step])))

    @torch.no_grad()
    def attach(module, inputs, result):
        logits = result[0]
        require(logits.ndim == 2 and logits.shape[0] == len(blocks)*length and logits.requires_grad,
                'Expected padded trainable logits')
        if nodes:
            device, dtype = logits.device, logits.dtype
            idx = torch.tensor(nodes, device=device)
            pos = {k:i for i,k in enumerate(nodes)}
            a,b = torch.tensor([(pos[i],pos[j]) for i,j in edges], device=device).T
            count, chosen, old, advantages = zip(*records)
            z = logits.index_select(0, idx)
            mask = torch.arange(z.shape[1], device=device) < torch.tensor(count, device=device)[:,None]
            require(max(count) <= z.shape[1] and torch.isfinite(z[mask]).all()
                    and torch.isneginf(z[~mask]).all() and np.isfinite(old).all()
                    and np.isfinite(advantages).all(), 'Malformed click logits or targets')
            logp = z.log_softmax(1)
            action = torch.tensor(chosen, device=device)[:,None]
            ratio = (logp.gather(1, action).flatten()-z.new_tensor(old)).exp()
            d = ratio.clamp(.8, 1.2)-1.
            # Clamp's derivative includes the two boundary values. Mask
            # before multiplication so a saturated ratio cannot give inf*0.
            slope = ratio.masked_fill((ratio < .8) | (ratio > 1.2), 0.)
            w = z.new_tensor(advantages)[b]
            coefficient = torch.zeros_like(d)
            coefficient.index_add_(0, a, w*d[b])
            coefficient.index_add_(0, b, w*d[a])
            # softmax - one_hot carries the minus sign of the minimized loss.
            change = logp.exp().scatter_add_(1, action, -torch.ones_like(action, dtype=dtype))
            change *= (coefficient*slope/choices)[:,None]
            require(torch.isfinite(change).all(), 'Invalid click correction')

        def add(grad):
            require(not stats and torch.isfinite(grad).all(), 'Repeated or invalid backward')
            stats.update(pairs=len(edges), choices=choices, original_norm=float(grad.double().norm()),
                         correction_norm=0., dot=0.)
            if not nodes:
                return grad
            stats.update(correction_norm=float(change.double().norm()),
                         dot=float((change.double()*grad.index_select(0, idx).double()).sum()))
            return grad.index_add(0, idx, change)

        logits.register_hook(add)

    return attach
