"""Disposable two-pass PPO replay. Omit null routes without changing message order.

From game/ use bench/neural/edge_scatter.py .neural/native-c2/scratch
--iteration 0 --device cpu --exe EXE --runtime BUN --audit-workers 1 --games 4.
Repeat with --iteration 1 to exercise restored AdamW moments. Both arms
include staging and all per-batch selector assembly in their timings.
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
from index_bench import profile
from pack_bench import capture, emit, trial
from resident import Resident


class Batch(NamedTuple):
    shape: tuple
    channels: tuple


class Routes:
    """Per-observation sparse edges, in increasing source order within each channel."""

    def __init__(self, board, info, indices):
        self.indices = indices  # includes Resident's repeated last observations
        first, self.widths = info[:, :2].T
        self.channels = []
        for col in (20, 21):
            source = np.flatnonzero(board[:, col])
            owner = np.searchsorted(first, source, side='right') - 1
            target = board[source, col]
            if (owner < 0).any() or (target < 1).any() or (target > self.widths[owner]).any():
                raise ValueError('Link destination outside its observation')
            counts = np.bincount(owner, minlength=len(info))
            slots = np.stack((source - first[owner], target - 1)).astype(np.int32)
            self.channels.append((counts, counts.cumsum() - counts, slots))

    def batch(self, ids, width, device):
        observations = self.indices[ids].ravel()
        n = len(observations)
        if not n or n * width > np.iinfo(np.int32).max or self.widths[observations].max() != width:
            raise ValueError('Expected the original board width and representable addresses')
        bases = np.arange(n, dtype=np.int32) * width
        parts = []
        for counts, starts, slots in self.channels:
            lengths = counts[observations]
            # Translate slices of the global table to the shuffled mini-batch.
            # Distinct rows at the same step never share an address range.
            offset = starts[observations] + lengths - lengths.cumsum()
            base = np.repeat(bases, lengths)
            select = np.arange(len(base)) + np.repeat(offset, lengths)
            parts.append(slots[:, select] + base)
        # One host upload, no shape or count read from the device.
        data = torch.from_numpy(np.concatenate(parts, axis=1)).to(device, non_blocking=True).long()
        return Batch((n, width), (data[:, :parts[0].shape[1]], data[:, parts[0].shape[1]:]))


def batch_routes(cache, blocks, width):
    ids = [cache.index[id(s), start] for s, start in blocks]
    batch = cache._links.batch(ids, width, cache.device)
    cache.dense_link_rows += 2 * batch.shape[0] * width
    for i, edges in enumerate(batch.channels):
        cache.link_rows[i] += edges.size(1)
    return batch


def members(net, pieces, board, offsets=None, prefix=0, link_bounds=None):
    if not torch.is_grad_enabled() and link_bounds is None:
        return type(net)._members(net, pieces, board, offsets, prefix)  # dense FP32 probe
    if (not net.training or not torch.is_grad_enabled() or offsets is not None or prefix
            or not isinstance(link_bounds, Batch) or link_bounds.shape != board.shape[:2]
            or pieces.shape[:2] != board.shape[:2]):
        raise ValueError('Expected staged routes for dense recurrent PPO')
    messages = net.send(pieces).flatten(0, 1)
    inbox = torch.zeros_like(messages)
    for edges in link_bounds.channels:
        source, target = edges.unbind(0)
        # Keep both scatter_add_ calls, even for entirely empty channels.
        # Repeated destinations retain their order; a source appears once per
        # channel. The empty case must still train send with zero gradients.
        sent = messages.index_select(0, source)
        inbox.scatter_add_(0, target[:, None].expand_as(sent), sent)
    return net.local_norm(pieces + net.receive(inbox.view(*board.shape[:2], -1)))


@contextmanager
def routing(net, sparse):
    if not sparse:
        yield
        return
    # Use the existing CPU staging hook. The cloned learner binds members
    # to its own parameters; no hook participates in collection or audit.
    with (patch('resident.link_ranges', Routes), patch.object(Resident, 'link_bounds', batch_routes),
          patch.object(net, '_members', MethodType(members, net))):
        yield


def benchmark(args):
    data = capture(args)
    net, _, _, config = data
    if (not net.linked or config.epochs != 2 or getattr(config, 'queued_ppo', False)
            or not torch.are_deterministic_algorithms_enabled()):
        raise ValueError('Require a deterministic linked two-pass learner')
    modes = ('padding', 'edges')
    times = {mode: [] for mode in modes}
    baseline = None
    net.configure_indexing('padding')
    try:
        for repeat in range(args.repeat + 1):
            for mode in (reversed(modes) if repeat % 2 else modes):
                sparse = mode == 'edges'
                layout = dict(bound_links=sparse, prefill=not args.no_prefill)
                with routing(net, sparse):
                    stats, vectors = trial(*data, mode, **layout)
                key = stats['state_sha256'], stats['metrics']
                names = ('parameter', 'optimizer', 'probe')
                hashes = {k + '_sha256': sha256(v.contiguous().numpy()).hexdigest()
                          for k, v in zip(names, vectors, strict=True)}
                if baseline is None:
                    baseline = key, vectors, hashes
                expected, original, reference = baseline
                delta = {k: float((x-y).abs().max()) for k, x, y in zip(names, vectors, original, strict=True)}
                if key != expected or hashes != reference or any(delta.values()):
                    raise RuntimeError('Changed parameters, moments, metrics or FP32 probe')
                if sparse:
                    if stats['dense_link_elements'] != sum(
                            m['padding']['board']['allocated'] for m in stats['metrics']) * 2 * net.send[0].out_features:
                        raise RuntimeError('Incomplete message coverage')
                    stats['selector_bytes'] = 8 * (stats['host_link_rows'] + stats['server_link_rows'])
                emit(exact=True, cold=repeat == 0, max_abs_delta=delta, **hashes, **stats)
                if repeat:
                    times[mode].append(stats['seconds'])
        if args.repeat:
            warm = {mode: median(t) for mode, t in times.items()}
            emit(warm_s=warm, speedup=warm['padding'] / warm['edges'])
        if args.profile_batches:
            for mode in modes:
                with routing(net, mode == 'edges'):
                    report = profile(data, args.profile_batches, expected, bound_links=mode == 'edges',
                                     prefill=not args.no_prefill)
                emit(arm=mode, profiled=args.profile_batches, exact=True, **report)
    finally:
        net.configure_indexing('dense')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, required=True)
    parser.add_argument('--device', required=True, choices=('cpu', 'cuda'))
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--audit-workers', type=positive, required=True)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--profile-batches', type=positive)
    parser.add_argument('--repeat', type=positive, default=0, help='Additional alternating warm pairs')
    parser.add_argument('--no-prefill', action='store_true', help='Apply E186 to both PPO arms')
    opts = parser.parse_args()
    opts.epochs = 2
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(opts)
