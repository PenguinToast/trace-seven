"""E841. Stage final credited histories directly for a grouped cloud learner.

Keep the original E721 ordering, model, optimizer, gather and two-pass
coverage checks. Only a single learner runs in each worker process.
The verifier imports neither Torch nor the native library on the operator.
"""
from hashlib import sha256
import os
from pathlib import Path
from unittest.mock import patch

import shared_epoch as shared
from shared_epoch import require


LIBRARIES = {
    'cpu': 'a8efb3d47952ea4c9c9920dd8ea3ee4f799ee5f7907ad838d59bbf9f74eef880',
    'cuda': '79303c97fd08a392e55d89f55adef83d46843741a54693b4635742502831ae7f',
}


def verify(log):
    require(log[-1]['warm_rate']['shared'] is True, 'expected a streamed shared learner')
    with patch.object(shared, 'LIBRARIES', LIBRARIES):
        return shared.verify(log)


def peaks(sequences):
    """E428 maximum inbox size over every live row, before unioning duplicates.

    Equal receivers with the same incoming messages can have different outgoing
    links. Count self deliveries (null senders) on the original observations.
    Copy only the two link columns in bounded chunks.
    """
    from itertools import chain, islice
    import numpy as np
    rows = chain.from_iterable(s.rows for s in sequences)
    peak = [0, 0]
    while group := list(islice(rows, 1024)):
        sizes = np.array([r[0] for r in group], dtype=np.int32)
        starts = sizes.cumsum()-sizes
        ends = starts+sizes
        links = np.concatenate([r[52:52+32*int(r[0])].reshape(-1, 32)[:, 20:22] for r in group])
        for channel in (0, 1):
            targets = links[:, channel]
            sources = np.flatnonzero(targets)
            ids = np.searchsorted(ends, sources, side='right')
            active = targets[sources]
            require(not np.any((active < 1) | (active > sizes[ids])), 'link outside observation')
            counts = np.bincount(starts[ids]+active-1, minlength=len(targets))
            counts += targets == 0
            peak[channel] = max(peak[channel], int(counts.max()))
    return peak


def library(device):
    if device == 'cpu':
        path = Path(os.environ.get('TRACE7_COMPACT_STREAM_LIBRARY', ''))
        require(os.name == 'nt' and path.is_absolute(), 'expected an absolute smoke library')
    else:
        require(device == 'cuda' and os.name == 'posix', 'expected Linux CUDA')
        path = Path('.neural/libcompact_stream.so').absolute()
    require(path.resolve(strict=True) == path and sha256(path.read_bytes()).hexdigest() == LIBRARIES[device],
            'changed streaming library')
    return path


class Streamed(shared._Shared):
    def finish(self):
        # Bind the actual table builder in the receipt. A baseline verifier
        # must reject the stream and the streamed verifier must reject E721.
        with patch.object(shared, 'LIBRARIES', LIBRARIES):
            return super().finish()


def prepare(args, sequences, spec, teacher_free, enabled):
    from encoder_graph import CAPACITIES, Plan
    from streaming_resident import stage
    require(enabled is True and teacher_free is True and args.resident and not args.pack_readout
            and args.length == 16 and CAPACITIES == shared.CAPACITIES, 'unexpected shared staging')
    layout = stage(sequences, spec, args.device, library(args.device))
    cache = layout.cache
    cache.ordered_peaks = peaks(sequences)
    base = shared.Ordered(args, cache, teacher_free)

    def ready(config, host):
        require(host is cache and config.device == args.device, 'wrong streaming cache')
        return Plan(layout, config, capture=config.device == 'cuda')

    with patch.object(shared, '_stage', ready):
        ordered = Streamed(args, base)
    return cache, ordered
