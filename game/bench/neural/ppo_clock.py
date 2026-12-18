"""Replay the padded PPO update with separate clock and operator passes.

Run on disposable clones of an independently checked Scratch capture.
CUDA events measure elapsed stream time (including submission gaps),
not occupied kernel time. CPU timestamps are for protocol tests only.
There is no device readback per marker. Time between updates includes
metric aggregation and Python batch scheduling. The clock and Kineto
must each reproduce the unobserved model, AdamW state and metrics.
"""
import argparse
from collections import Counter
from contextlib import contextmanager, ExitStack
import os
from pathlib import Path
import sys
from time import perf_counter
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalogue_backward import _mark
from collect import positive
from index_bench import configure_arm, profile, replay
from pack_bench import capture, emit


PHASES = ('gather', 'inputs', 'backbone', 'memory', 'readout', 'loss', 'backward', 'clip', 'adam')
READS = ('board', 'actions')


def split(stamps, elapsed):
    """Partition a single update, charging each nested catalogue read once."""
    order = [name for name, _ in stamps]
    if tuple(name for name in order if '.' not in name) != (*PHASES, 'end'):
        raise ValueError('Missing or disordered PPO phase')
    reads = order[order.index('backward') + 1:order.index('clip')]
    if (len(order) != len(PHASES) + 5 or len(reads) != 4
            or {tuple(reads[:2]), tuple(reads[2:])} != {(k + '.start', k + '.end') for k in READS}):
        raise ValueError('Expected two non-overlapping catalogue nodes within backward')
    result = Counter()
    for (name, a), (_, b) in zip(stamps, stamps[1:]):
        key, _, tag = name.partition('.')
        result['backward' if tag == 'end' else key] += elapsed(a, b)
    return result


def _sync(device):
    if device.type == 'cuda':
        torch.cuda.synchronize(device)


@contextmanager
def wall(net, optimizer, cache):
    result = {}
    _sync(net.device)
    start = perf_counter()
    yield result
    _sync(net.device)
    result['seconds'] = perf_counter() - start


@contextmanager
def observe(net, optimizer, cache):
    if net._index_mode != 'padding' or not net.linked or net.relation is not None:
        raise ValueError('Expected the ordinary linked policy with catalogue padding')
    records, result = [], {}
    cuda = net.device.type == 'cuda'
    stream = torch.cuda.current_stream(net.device) if cuda else None

    def stamp(name):
        if cuda:
            if torch.cuda.current_stream(net.device) != stream:
                raise RuntimeError('Clock markers crossed CUDA streams')
            event = torch.cuda.Event(enable_timing=True)
            event.record(stream)
        else:
            event = perf_counter()
        records[-1][0].append((name, event))

    gather = cache.gather
    clip = torch.nn.utils.clip_grad_norm_
    zero = optimizer.zero_grad

    def gathered(*args, **kwargs):
        records.append(([], []))
        stamp('gather')
        return gather(*args, **kwargs)

    def backward(*args, **kwargs):
        out = zero(*args, **kwargs)
        stamp('backward')
        return out

    def clipping(*args, **kwargs):
        stamp('clip')
        return clip(*args, **kwargs)

    def read(table, index):
        # Do not replace the autograd operation or alter the accumulation.
        # The ordinary policy reads the board and then the legal menu.
        widths = records[-1][1]
        kind = READS[len(widths)]
        widths.append(index.numel())
        output = table[index]
        output.grad_fn.register_prehook(lambda *_: stamp(kind + '.start'))
        output.grad_fn.register_hook(lambda *_: stamp(kind + '.end'))
        return output

    with ExitStack() as hooks:
        hooks.enter_context(patch.object(cache, 'gather', gathered))
        hooks.enter_context(patch.object(optimizer, 'zero_grad', backward))
        hooks.enter_context(patch.object(torch.nn.utils, 'clip_grad_norm_', clipping))
        hooks.enter_context(net.text.register_forward_hook(_mark(net.design.num_embeddings, read)))
        for module, name in ((net, 'inputs'), (net.blocks[0], 'backbone'),
                             (net.history, 'memory'), (net.readout, 'readout')):
            hooks.enter_context(module.register_forward_pre_hook(lambda *_, phase=name: stamp(phase)))
        hooks.enter_context(net.register_forward_hook(lambda *_: stamp('loss')))
        hooks.enter_context(optimizer.register_step_pre_hook(lambda *_: stamp('adam')))
        hooks.enter_context(optimizer.register_step_post_hook(lambda *_: stamp('end')))
        with wall(net, optimizer, cache) as measurement:
            yield result
    if not records:
        raise ValueError('No complete PPO updates')
    elapsed = (lambda a, b: a.elapsed_time(b)) if cuda else (lambda a, b: (b - a) * 1000)
    phases, slots = Counter(), Counter()
    gap = 0.
    last = None
    for stamps, widths in records:
        phases.update(split(stamps, elapsed))
        slots.update(dict(zip(READS, widths, strict=True)))
        if last is not None:
            gap += elapsed(last, stamps[0][1])
        last = stamps[-1][1]
    result.update(clock='cuda' if cuda else 'cpu', updates=len(records), slots=dict(slots),
                  phase_ms=dict(phases), between_ms=gap, observed_s=measurement['seconds'])


def benchmark(data, batches=None):
    net, _, _, args = data
    if args.epochs != 2 or getattr(args, 'queued_ppo', False):
        raise ValueError('Expected two ordinary PPO passes')
    layout = configure_arm(net, 'padding')
    try:
        expected, _ = replay(data, **layout)
        actual, plain = replay(data, observer=wall, **layout)
        measured, result = replay(data, observer=observe, **layout)
        if measured != expected or actual != expected:
            raise RuntimeError('Clock changed state, optimizer or metrics')
        emit(**result, plain_s=plain['seconds'], state_sha256=actual[0], metrics=actual[1], exact=True)
        if batches:
            emit(profiled=batches, **profile(data, batches, expected, **layout))
    finally:
        net.configure_indexing('dense')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, required=True)
    parser.add_argument('--device', choices=('cuda', 'cpu'), required=True)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--audit-workers', type=positive, required=True)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--profile-batches', type=positive)
    opts = parser.parse_args()
    opts.epochs = 2
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(capture(opts), opts.profile_batches)
