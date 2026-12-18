"""E274. Compare two full Resident passes on a fresh verified E217 capture.

The paired wall times include staging. Two separate replays time the stream
between successive markers, including submission gaps. The lookup span starts
after text projection and ends before piece projection. It includes catalogue
construction, IDs, zone addition and narrow feature transforms. No model saved.
"""
import argparse
from collections import Counter
from contextlib import contextmanager, ExitStack, nullcontext
from hashlib import sha256
import math
import os
from pathlib import Path
from statistics import median
import sys
from time import perf_counter
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from index_bench import replay
from pack_bench import capture, emit, trial
from ppo_clock import wall
from zone_catalogue import routed

PHASES = ('gather', 'inputs', 'lookup', 'pieces', 'backbone', 'memory', 'readout',
          'loss', 'backward', 'clip', 'adam')


@contextmanager
def observe(net, optimizer, cache):
    """No autograd hooks. The candidate owns the computed catalogue."""
    cuda = net.device.type == 'cuda'
    stream = torch.cuda.current_stream(net.device) if cuda else None
    records, result = [], {}

    def stamp(name):
        if cuda:
            if torch.cuda.current_stream(net.device) != stream:
                raise RuntimeError('Clock markers crossed CUDA streams')
            tick = torch.cuda.Event(enable_timing=True)
            tick.record(stream)
        else:
            tick = perf_counter()
        records.append((name, tick))

    def mark(fn, name, after=False):
        def call(*args, **kwargs):
            if not after:
                stamp(name)
            out = fn(*args, **kwargs)
            if after:
                stamp(name)
            return out
        return call

    with ExitStack() as hooks:
        hooks.enter_context(patch.object(cache, 'gather', mark(cache.gather, 'gather')))
        hooks.enter_context(patch.object(optimizer, 'zero_grad', mark(optimizer.zero_grad, 'backward', True)))
        nn = torch.nn.utils
        hooks.enter_context(patch.object(nn, 'clip_grad_norm_', mark(nn.clip_grad_norm_, 'clip')))
        for module, name in ((net, 'inputs'), (net.piece, 'pieces'), (net.blocks[0], 'backbone'),
                             (net.history, 'memory'), (net.readout, 'readout')):
            hooks.enter_context(module.register_forward_pre_hook(lambda *_, key=name: stamp(key)))
        hooks.enter_context(net.text.register_forward_hook(lambda *_: stamp('lookup')))
        hooks.enter_context(net.register_forward_hook(lambda *_: stamp('loss')))
        hooks.enter_context(optimizer.register_step_pre_hook(lambda *_: stamp('adam')))
        hooks.enter_context(optimizer.register_step_post_hook(lambda *_: stamp('end')))
        with wall(net, optimizer, cache) as t:
            yield result

    order = (*PHASES, 'end')
    updates = len(records) // len(order)
    if not updates or tuple(name for name, _ in records) != order * updates:
        raise ValueError('Incomplete or reordered PPO phase clock')
    ms = Counter()
    for (key, a), (_, b) in zip(records, records[1:]):
        ms[key] += a.elapsed_time(b) if cuda else (b - a) * 1000
    result.update(clock='cuda' if cuda else 'cpu', updates=updates, observed_s=t['seconds'],
                  between_ms=ms.pop('end', 0.), phase_ms=dict(ms))


def coverage(stats, metrics, net, batch):
    if stats is None:
        return {}
    updates = sum(math.ceil(m['padding']['steps']['allocated'] / batch) for m in metrics)
    rows = sum(m['padding']['board']['allocated'] for m in metrics)
    pairs = (net.design.num_embeddings + 128) * net.zone.num_embeddings
    if stats != dict(calls=updates, reads=2*updates, rows=rows, pairs=updates*pairs):
        raise RuntimeError('Incomplete joint lookup coverage')
    return dict(joint=dict(stats))


def benchmark(opts):
    data = capture(opts)
    net, _, _, config = data
    if (not net.linked or config.epochs != 2 or getattr(config, 'queued_ppo', False)
            or not torch.are_deterministic_algorithms_enabled()):
        raise ValueError('Require an ordinary deterministic two-pass learner')
    arms = ('joint', 'padding') if opts.reverse else ('padding', 'joint')
    times = {k: [] for k in arms}
    baseline = None
    names = ('parameter', 'optimizer', 'probe')
    net.configure_indexing('padding')
    try:
        for i in range(opts.repeat + 2):
            for arm in (arms[::-1] if i % 2 else arms):
                clocked = i == opts.repeat + 1
                with routed(net) if arm == 'joint' else nullcontext() as stats:
                    if clocked:
                        key, clock = replay(data, observer=observe, prefill=True)
                    else:
                        row, vectors = trial(*data, arm, prefill=True)
                        key = row['state_sha256'], row['metrics']
                count = coverage(stats, key[1], net, config.batch)
                if clocked:
                    if key != expected:
                        raise RuntimeError('Clock changed trained state or metrics')
                    emit(arm=arm, exact=True, state_sha256=key[0], metrics=key[1], **count, **clock)
                    continue
                hashes = {k + '_sha256': sha256(v.contiguous().numpy()).hexdigest()
                          for k, v in zip(names, vectors, strict=True)}
                if baseline is None:
                    baseline = key, hashes, vectors
                expected, reference, original = baseline
                delta = {k: float((x-y).abs().max()) for k, x, y in zip(names, vectors, original, strict=True)}
                if key != expected or hashes != reference or any(delta.values()):
                    raise RuntimeError('Changed parameters, optimizer, metrics or FP32 probe')
                emit(**row, cold=i == 0, exact=True, max_abs_delta=delta, **hashes, **count)
                if i:
                    times[arm].append(row['seconds'])
        warm = {k: median(v) for k, v in times.items()}
        emit(warm_s=warm, speedup=warm['padding']/warm['joint'])
    finally:
        net.configure_indexing('dense')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, required=True)
    parser.add_argument('--device', required=True, choices=('cpu', 'cuda'))
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--audit-workers', type=positive, required=True)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--repeat', type=positive, default=2)
    parser.add_argument('--reverse', action='store_true')
    args = parser.parse_args()
    args.epochs = 2
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(args)
