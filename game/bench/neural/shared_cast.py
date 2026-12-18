"""Offline PPO probe for sharing the BF16 input of both board projections.

Run from game/ with a local audited compact-pass folder, --exe and --runtime
as in pack_bench.py. CPU forces BF16 only inside both replayed updates. This
compares two ways of doing those updates, not CPU against CUDA or BF16
against FP32. The rollouts and final probes always use the original model.
Use --cast-only without other arguments for an isolated CPU memory test.
"""
import argparse
from contextlib import contextmanager, nullcontext
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter
from unittest.mock import patch

import torch


class _TwinCast(torch.autograd.Function):
    """Two autograd edges on one allocation. Sum *after* widening to FP32."""
    @staticmethod
    def forward(ctx, source):
        ctx.set_materialize_grads(False)
        shared = source.bfloat16()
        # Returning the very same object twice would merge the gradient edges.
        return shared, shared.view_as(shared)

    @staticmethod
    def backward(ctx, first, second):
        if first is None:
            return second.float() if second is not None else None
        # float() allocates a private accumulator from the BF16 derivative.
        # The mixed addition widens the second operand before summing it.
        result = first.float()
        return result if second is None else result.add_(second)


@contextmanager
def shared_cast(net):
    """Install only around one sequential, dense PPO trial (including deepcopy)."""
    if not net.linked or tuple(net._board_reads) != (0, 2) or len(net.blocks) != 3:
        raise ValueError('Expected a three-block v2 policy with two board reads')
    a, b = net.blocks[0].kv, net.blocks[2].kv
    if a is b or any(type(layer) is not torch.nn.Linear for layer in (a, b)):
        raise ValueError('Expected separate board projections')
    stats = dict(pairs=0, frames=0, elements=0, max_saved_bytes=0)
    pending = None
    active = True

    def cast(layer, inputs):
        nonlocal pending
        if not active or not layer.training or not torch.is_grad_enabled():
            return
        source, = inputs
        if not torch.is_autocast_enabled(source.device.type):
            return
        if (pending is not None or torch.get_autocast_dtype(source.device.type) != torch.bfloat16
                or source.dtype != torch.float32 or not source.requires_grad or source.ndim != 3):
            raise ValueError('Expected a single dense FP32 board and menu under BF16 autocast')
        first, second = _TwinCast.apply(source)
        pending = source, source._version, second
        return (first,)

    def reuse(layer, inputs):
        nonlocal pending
        if pending is None:
            return
        source, version, second = pending
        pending = None
        if (inputs[0] is not source or source._version != version or not layer.training
                or not torch.is_grad_enabled() or not torch.is_autocast_enabled(source.device.type)
                or torch.get_autocast_dtype(source.device.type) != torch.bfloat16):
            raise ValueError('The second projection must read the same unchanged tensor')
        stats['pairs'] += 1
        stats['frames'] += len(source)
        stats['elements'] += source.numel()
        stats['max_saved_bytes'] = max(stats['max_saved_bytes'], second.nbytes)
        return (second,)

    with a.register_forward_pre_hook(cast), b.register_forward_pre_hook(reuse):
        try:
            yield stats
            if pending is not None:
                raise RuntimeError('Missing second board read')
        finally:
            pending, active = None, False


def cast_only():
    """Measure just two casts and the reverse edge, with no attention or PPO."""
    generator = torch.Generator(device='cpu').manual_seed(23)
    source = torch.randn(1024, 144, 192, requires_grad=True, generator=generator)
    inputs = [torch.empty_like(source, dtype=torch.bfloat16).normal_(generator=generator) for _ in range(2)]
    times = {'ordinary': [], 'shared': []}
    reference = None
    for i in range(5):
        for arm in (times if i % 2 == 0 else reversed(times)):
            start = perf_counter()
            pair = _TwinCast.apply(source) if arm == 'shared' else (source.bfloat16(), source.bfloat16())
            grad, = torch.autograd.grad(pair, source, inputs)
            elapsed = perf_counter() - start
            if reference is None:
                reference = grad
            elif not torch.equal(reference, grad):
                raise RuntimeError('CPU derivative changed')
            if i:
                times[arm].append(elapsed * 1000)
            del pair, grad
    return dict(shape=list(source.shape), saved_bytes=inputs[0].nbytes, exact=True,
                warm_ms=times, median_ms={arm: median(rows) for arm, rows in times.items()})


def benchmark(opts):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import learning
    from pack_bench import capture, emit, trial

    data = capture(opts)
    net, _, _, cfg = data
    net.configure_indexing('padding')
    if not cfg.profile:
        raise ValueError('Need logged allocation counts to check shared-cast coverage')
    if opts.device == 'cuda' and not (cfg.bf16 and torch.cuda.is_bf16_supported()):
        raise ValueError('Requires a BF16 capture on supported hardware')
    original = learning.update

    def cpu_bf16(net, optimizer, blocks, length, rl, amp, *args, **kwargs):
        if not rl or amp or net.device.type != 'cpu':
            raise ValueError('Expected the stock CPU PPO path')
        return original(net, optimizer, blocks, length, rl, True, *args, **kwargs)

    baseline = None
    warm = {'padding': [], 'shared': []}
    cpu = opts.device == 'cpu'
    with patch.object(learning, 'update', cpu_bf16) if cpu else nullcontext():
        for repeat in range(opts.repeat + 1):
            for arm in (warm if repeat % 2 == 0 else reversed(warm)):
                with shared_cast(net) if arm == 'shared' else nullcontext() as stats:
                    report, vectors = trial(*data, arm)
                fingerprint = report['state_sha256'], report['metrics']
                if baseline is None:
                    baseline, reference = fingerprint, vectors
                if (fingerprint != baseline or any(not torch.equal(x, y) or not torch.isfinite(x).all()
                                                   for x, y in zip(reference, vectors, strict=True))):
                    raise RuntimeError(f'{arm} changed model, optimizer, metrics or FP32 probe')
                if arm == 'shared':
                    slots = [m['padding'] for m in report['metrics']]
                    frames = sum(s['steps']['allocated'] for s in slots)
                    elements = net.width * sum(s[key]['allocated'] for key in ('board', 'actions') for s in slots)
                    if not stats['pairs'] or (stats['frames'], stats['elements']) != (frames, elements):
                        raise RuntimeError('Shared cast missed a PPO source')
                emit(**report, cast=stats, repeat=repeat, exact=True, cpu_bf16=cpu)
                if repeat:
                    warm[arm].append(report['seconds'])
    if opts.repeat:
        emit(warm_seconds={k: median(v) for k, v in warm.items()},
             ratio=median(warm['padding']) / median(warm['shared']))


if __name__ == '__main__':
    if sys.argv[1:] == ['--cast-only']:
        torch.set_num_threads(1)
        print(json.dumps(cast_only(), allow_nan=False))
        sys.exit()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, default=0)
    parser.add_argument('--games', type=int, default=2)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--runtime', required=True)
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    parser.add_argument('--audit-workers', type=int, default=1)
    parser.add_argument('--repeat', type=int, default=2, help='warm repeats after the first comparison')
    options = parser.parse_args()
    if options.iteration < 0 or options.games < 1 or options.audit_workers < 1 or options.repeat < 0:
        parser.error('Use a nonnegative round and repeat count and positive games and audit workers')
    options.epochs = 2
    benchmark(options)
