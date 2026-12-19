"""Standalone two-pass PPO comparison of dense and compact host/server messages.

From game/ use python -B bench/neural/inbox_bench.py .neural/native-c2/scratch
--iteration 0 --device cpu --exe EXE --runtime BUN --audit-workers 1 --games 4.
Omit --games to use the full rotation. The later rotation restores AdamW.
Run --repeat 2 for both warm orders. No checkpoint is written.
"""
import argparse
from contextlib import contextmanager
from hashlib import sha256
import os
from pathlib import Path
from statistics import median
import sys
from types import MethodType
from typing import NamedTuple
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from pack_bench import capture, emit, trial
from resident import Resident


class Batch(NamedTuple):
    shape: tuple
    sources: tuple


def channel(links, first, widths):
    """Keep each addressed slot's entire contribution sequence, including its null self-send."""
    if links[0] != 0:
        raise ValueError('Nonempty dummy row')
    live = links != 0
    source = np.flatnonzero(live)
    rows = np.arange(len(first))
    owner = np.repeat(rows, np.add.reduceat(live, first, dtype=np.int16))
    target = links[source]
    if (target < 1).any() or (target > widths[owner]).any():
        raise ValueError('Link destination outside its own board')
    live[first[owner] + target - 1] = True
    counts = np.add.reduceat(live, first, dtype=np.int16)
    total = counts.cumsum()
    start = total - counts
    owner = np.repeat(rows, counts)
    slot = np.flatnonzero(live) - first[owner]
    rank = np.arange(len(slot)) - start[owner]
    k = max(1, int(counts.max()))
    table = np.broadcast_to(np.arange(k, dtype=np.int16), (len(first), k)).copy()
    table[owner, rank] = slot

    # Fill each short row with distinct null sources, avoiding even artificial
    # collisions with real destinations. Every retained source outside its own
    # prefix displaces exactly one unused slot inside it. Pair them in order.
    inside = slot < counts[owner]
    if not inside.any():
        # Common with registrations at the front: every prefix slot is free.
        used = slot < k
        table[owner[used], slot[used]] = rank[used]
        return table, counts
    free = np.ones(len(slot), dtype=bool)
    free[start[owner[inside]] + slot[inside]] = False
    out, src = owner[~inside], slot[~inside]
    hole = np.flatnonzero(free) - start[out]
    used = src < k
    table[out[used], src[used]] = hole[used]
    return table, counts


class Layout:
    def __init__(self, board, info, indices):
        self.indices = indices
        first, self.widths = info[:, :2].T
        if (not len(first) or first[0] != 1 or (self.widths <= 0).any()
                or self.widths.max() > 32767 or not np.array_equal(
                    first + self.widths, np.r_[first[1:], len(board)])):
            raise ValueError('Expected contiguous physical boards and one padding row')
        self.channels = [channel(board[:, col], first, self.widths) for col in (20, 21)]

    def batch(self, ids, width, device):
        rows = self.indices[ids].ravel()
        if not len(rows) or self.widths[rows].max() != width:
            raise ValueError('Expected the original dense board width')
        lengths = [max(1, int(counts[rows].max())) for _, counts in self.channels]
        parts = [table[rows, :k] for (table, _), k in zip(self.channels, lengths)]
        packed = torch.from_numpy(np.concatenate(parts, axis=1)).to(device, non_blocking=True)
        return Batch((len(rows), width), packed.long().split(lengths, dim=1))


def batch_routes(cache, blocks, width):
    ids = [cache.index[id(s), start] for s, start in blocks]
    batch = cache._links.batch(ids, width, cache.device)
    cache.dense_link_rows += 2 * batch.shape[0] * width
    for i, slots in enumerate(batch.sources):
        cache.link_rows[i] += slots.numel()
    return batch


class Inbox(torch.autograd.Function):
    @staticmethod
    def forward(ctx, messages, links, host, server):
        ctx.save_for_backward(links)
        inbox = torch.zeros_like(messages)
        for slot, column in zip((host, server), links.unbind(2), strict=True):
            dest = column.gather(1, slot)
            index = torch.where(dest > 0, dest - 1, slot)
            outgoing = messages.gather(1, slot.unsqueeze(-1).expand(-1, -1, messages.size(2)))
            sent = outgoing * (dest > 0).unsqueeze(-1)
            # Keep exactly the two original rank-three, dimension-one scatters.
            inbox.scatter_add_(1, index.unsqueeze(-1).expand_as(sent), sent)
        return inbox

    @staticmethod
    def backward(ctx, grad):
        # Restore the dense derivative directly. Differentiating a source gather
        # would introduce another deterministic scatter for each channel.
        links, = ctx.saved_tensors
        origin = torch.arange(links.size(1), device=grad.device)

        def routed(dest):
            slots = torch.where(dest > 0, dest - 1, origin)
            return grad.gather(1, slots.unsqueeze(-1).expand_as(grad)) * (dest > 0).unsqueeze(-1)

        return routed(links[:, :, 1]) + routed(links[:, :, 0]), None, None, None


def members(net, pieces, board, offsets=None, prefix=0, link_bounds=None):
    if not torch.is_grad_enabled() and link_bounds is None:
        return type(net)._members(net, pieces, board, offsets, prefix)
    if (not net.training or not torch.is_grad_enabled() or offsets is not None or prefix
            or not isinstance(link_bounds, Batch) or link_bounds.shape != board.shape[:2]
            or pieces.shape[:2] != board.shape[:2]):
        raise ValueError('Expected resident unshared training boards')
    inbox = Inbox.apply(net.send(pieces), board[:, :, 20:22], *link_bounds.sources)
    return net.local_norm(pieces + net.receive(inbox))


@contextmanager
def compact(net):
    with (patch('resident.link_ranges', Layout), patch.object(Resident, 'link_bounds', batch_routes),
          patch.object(net, '_members', MethodType(members, net))):
        yield


def benchmark(args):
    data = capture(args)
    net, _, _, config = data
    if (not net.linked or config.epochs != 2 or getattr(config, 'queued_ppo', False)
            or not torch.are_deterministic_algorithms_enabled()):
        raise ValueError('Expected deterministic two-pass resident PPO')
    modes = ('padding', 'inbox')
    times = {mode: [] for mode in modes}
    baseline = None
    old = net._index_mode
    net.configure_indexing('padding')
    try:
        for repeat in range(args.repeat + 1):
            for mode in (reversed(modes) if repeat % 2 else modes):
                if mode == 'inbox':
                    with compact(net):
                        stats, values = trial(*data, mode, bound_links=True, prefill=not args.no_prefill)
                    dense = sum(m['padding']['board']['allocated'] for m in stats['metrics'])
                    if stats['dense_link_elements'] != 2 * dense * net.send[0].out_features:
                        raise RuntimeError('Incomplete routing in PPO')
                    stats['selector_bytes'] = 2 * (stats['host_link_rows'] + stats['server_link_rows'])
                else:
                    stats, values = trial(*data, mode, prefill=not args.no_prefill)
                vectors = dict(zip(('parameter', 'optimizer', 'probe'), values, strict=True))
                hashes = {k: sha256(v.contiguous().numpy()).hexdigest() for k, v in vectors.items()}
                if baseline is None:
                    baseline = stats, vectors, hashes
                plain, refs, expected = baseline
                diff = {k: float((refs[k]-v).abs().max()) for k, v in vectors.items()}
                exact = (hashes == expected and not any(diff.values())
                         and stats['state_sha256'] == plain['state_sha256'] and stats['metrics'] == plain['metrics'])
                emit(cold=not repeat, exact=exact, hashes=hashes, max_abs_delta=diff, **stats)
                if not exact:
                    raise RuntimeError('Changed parameters, moments, metrics or FP32 probe')
                if repeat:
                    times[mode].append(stats['seconds'])
        if args.repeat:
            warm = {mode: median(t) for mode, t in times.items()}
            emit(warm_s=warm, speedup=warm['padding']/warm['inbox'])
    finally:
        net.configure_indexing(old)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, required=True)
    parser.add_argument('--device', required=True, choices=('cpu', 'cuda'))
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--audit-workers', type=positive, required=True)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--repeat', type=positive, default=0)
    parser.add_argument('--no-prefill', action='store_true', help='Disable sentinel prefill in both PPO arms')
    opts = parser.parse_args()
    opts.epochs = 2
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(opts)
