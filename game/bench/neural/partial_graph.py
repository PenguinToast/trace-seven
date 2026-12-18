"""Disposable exact-shape PPO graph probe on an audited compact capture.

From game/ run e.g. python -B bench/neural/partial_graph.py .neural/native-c2/scratch
--iteration 0 --device cuda --exe EXE --runtime bun --audit-workers 12 --slots 8
--repeat 2 --arms middle readout both. To score a frozen menu plan on another
capture, supply --widths followed by the first run's selected menu widths.

E217 timing scope: two PPO passes on a Resident clone. No rollout, staging,
checkpoint writes or post-update probe inside the clock. Graph installation
(including warmup) is timed separately. The four-round estimate assumes one
installation, unchanged shapes and four identical update timings. It is not
a measured sustained rate. CPU dispatches through ordinary blocks to check
routing and update parity only. No replay, shared graph pools or new padding.
"""
import argparse
from collections import Counter
from contextlib import contextmanager, ExitStack
from copy import copy
import gc
from hashlib import sha256
import os
from pathlib import Path
from statistics import median
import sys
from time import perf_counter
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from index_bench import configure_arm, replay
from learning import batches
from model import Block
from pack_bench import capture, emit, probe


ARMS = ('middle', 'readout', 'both')
OPTIONS = (*ARMS, 'cast')


def menu_plan(sequences, args, slots, widths=None):
    """Use a private copy of the ordinary two-pass schedule, including tails."""
    full = args.batch // args.length * args.length
    rng = np.random.default_rng(args.seed)
    shapes = Counter()
    for _ in range(args.epochs):
        for chunk in batches(sequences, args.length, args.batch, rng, bucket=args.bucket):
            width = max(int(row[1]) for seq, start in chunk for row in seq.rows[start:start + args.length])
            shapes[len(chunk)*args.length, width] += 1
    fit = {w: count for (n, w), count in shapes.items() if n == full}
    if not fit or slots < 1:
        raise ValueError('Need a full batch and a positive shape capacity')
    if widths is None:
        widths = sorted(fit, key=lambda w: (-fit[w], w))[:slots]
    if (not widths or len(set(widths)) != len(widths) or len(widths) > slots
            or any(type(w) is not int or w <= 0 for w in widths)):
        raise ValueError('Expected distinct positive menu widths within capacity')
    # A pinned width absent this round cannot hit. Never allocate arbitrary
    # graph sizes supplied from the command line.
    selected = [w for w in widths if w in fit]
    return dict(full=full, widths=list(widths), selected=selected, updates=sum(shapes.values()),
                steps=sum(n*c for (n, _), c in shapes.items()),
                tails=sum(shapes.values()) - sum(fit.values()),
                action_slots=sum(n*w*c for (n, w), c in shapes.items()),
                readout_hits=sum(fit[w] for w in selected),
                readout_slots=sum(full*w*fit[w] for w in selected))


def _capture(block, shapes):
    # make_graphed_callables modifies a module's forward. Each shape gets
    # its own shell and pool, sharing the real learner's parameter objects.
    shell = copy(block)
    device = block.query.weight.device
    if device.type == 'cpu':
        return shell
    inputs = tuple(torch.zeros(shape, device=device, dtype=torch.float32, requires_grad=True)
                   for shape in shapes)
    # Cache-free autocast puts parameter casts inside the captured graph.
    # AdamW updates those parameters in place between replays.
    with torch.autocast('cuda', dtype=torch.bfloat16, cache_enabled=False):
        return torch.cuda.make_graphed_callables(shell, inputs)


def _stage(block, full, latents, widths, readout, stats):
    original = block.forward
    device = block.query.weight.device
    width = block.query.in_features
    latent = (full, latents, width)
    targets = {}
    for w in widths:
        shapes = ((full, w, width), latent) if readout else (latent,)
        targets[w] = _capture(block, shapes)
    stats.update(calls=0, hits=0, tails=0, misses=0, hit_slots=0,
                 captures=len(targets) if device.type == 'cuda' else 0)

    def route(x, source=None, valid=None, readout_index=None, registered=None, board_kv=None):
        if (valid is not None or readout_index is not None or registered is not None or board_kv is not None
                or (source is not None) != readout or not torch.is_grad_enabled() or not block.training):
            raise ValueError('Expected unmasked, dense, ordinary PPO')
        stats['calls'] += 1
        if len(x) != full:
            stats['tails'] += 1
            return original(x, source)
        if x.size(1) not in targets:
            stats['misses'] += 1
            return original(x, source)
        inputs = (x, source) if readout else (x,)
        if (x.shape != (full, x.size(1), width) or (readout and source.shape != latent)
                or any(t.device != device or t.dtype != torch.float32 or not t.requires_grad
                       or not t.is_contiguous() for t in inputs)):
            raise ValueError('Unexpected input for exact-shape replay')
        stats['hits'] += 1
        stats['hit_slots'] += full * x.size(1)
        target = targets[x.size(1)]
        if device.type == 'cpu':
            return target(*inputs)
        if not torch.is_autocast_enabled() or torch.get_autocast_dtype('cuda') != torch.bfloat16:
            raise ValueError('Expected PPO BF16 autocast on CUDA')
        with torch.autocast('cuda', dtype=torch.bfloat16, cache_enabled=False):
            return target(*inputs)

    return route


@contextmanager
def routing(net, arm, plan):
    if (arm not in ('padding', *OPTIONS) or net._index_mode != 'padding' or not net.linked
            or net._pack_moves or len(net.blocks) != 3 or tuple(net._board_reads) != (0, 2)
            or net.relation is not None or net.action_attention is not None
            or any(type(b) is not Block for b in (net.blocks[1], net.readout))):
        raise ValueError('Expected the ordinary padded three-block policy')
    stats = {}
    if arm == 'cast':
        # Isolate the two shared board reads from graph replay. Record the
        # actual number of casts so a disabled autocast cannot look faster.
        from shared_cast import shared_cast
        with shared_cast(net) as counts:
            stats['cast'] = counts
            yield stats
        if counts['pairs'] != plan['updates'] or counts['frames'] != plan['steps']:
            raise RuntimeError('Shared cast missed an optimizer update')
        return
    with ExitStack() as stack:
        for name, block in (('middle', net.blocks[1]), ('readout', net.readout)):
            if arm not in (name, 'both'):
                continue
            widths = plan['selected'] if name == 'readout' else [len(net.queries)]
            if not widths:
                raise ValueError('No full batch uses any selected menu width')
            stats[name] = {}
            route = _stage(block, plan['full'], len(net.queries), widths, name == 'readout', stats[name])
            stack.enter_context(patch.object(block, 'forward', route))
        yield stats
    for name, counts in stats.items():
        hits = plan['readout_hits'] if name == 'readout' else plan['updates'] - plan['tails']
        slots = plan['readout_slots'] if name == 'readout' else hits * plan['full'] * len(net.queries)
        if (counts['calls'] != plan['updates'] or counts['hits'] != hits
                or counts['tails'] != plan['tails'] or counts['hit_slots'] != slots):
            raise RuntimeError('Graph routing disagrees with the original two-pass schedule')


def _digest(tensors):
    # Match the parameter, optimizer and probe vectors in index_bench.
    vector = torch.cat([t.detach().flatten() for t in tensors]).cpu()
    if not torch.isfinite(vector).all():
        raise RuntimeError('Nonfinite PPO state or probe')
    return sha256(vector.numpy().tobytes()).hexdigest()


def timed(data, plan, arm):
    @contextmanager
    def observe(net, optimizer, cache):
        cuda = net.device.type == 'cuda'

        def clock():
            if cuda:
                torch.cuda.synchronize(net.device)
            return perf_counter()

        if cuda:
            torch.cuda.reset_peak_memory_stats(net.device)
        report = {}
        start = clock()
        with routing(net, arm, plan) as stats:
            ready = clock()
            yield report
            stop = clock()
        peak = torch.cuda.max_memory_allocated(net.device) // 2**20 if cuda else None
        # No graph path or mixed precision for the common FP32 probe.
        values = probe(net, cache, cache.sequences)
        moments = (t for p in net.parameters() for t in optimizer.state.get(p, {}).values())
        report.update(setup_s=ready-start, ppo_s=stop-ready, total_s=stop-start, peak_mib=peak,
                      stages=stats, probe_sha256=_digest([values]), parameter_sha256=_digest(net.parameters()),
                      optimizer_sha256=_digest(moments))

    # A graph wrapper can reference its own forward. Release prior pools
    # before cloning the next learner, never in an update timing interval.
    gc.collect()
    (digest, metrics), report = replay(data, observer=observe)
    if (len(metrics) != 2 or sum(m['padding']['steps']['allocated'] for m in metrics) != plan['steps']
            or sum(m['padding']['actions']['allocated'] for m in metrics) != plan['action_slots']):
        raise RuntimeError('Unexpected allocation in replayed PPO metrics')
    report.update(arm=arm, state_sha256=digest, metrics=metrics)
    return report


def benchmark(data, *, slots=8, widths=None, repeat=2, arms=ARMS):
    net, _, sequences, args = data
    if (args.epochs != 2 or args.bucket is not True or args.belief_mode != 'none'
            or getattr(args, 'queued_ppo', False) or net._index_mode != 'dense' or net._pack_moves
            or not arms or len(set(arms)) != len(arms) or not set(arms) <= set(OPTIONS) or repeat < 1
            or ('cast' in arms and net.device.type != 'cuda')
            or (net.device.type == 'cuda' and (not args.bf16 or not torch.cuda.is_bf16_supported()))):
        raise ValueError('Expected two ordinary bucketed PPO passes and distinct graph arms')
    start = perf_counter()
    plan = menu_plan(sequences, args, slots, widths)
    emit(plan=plan, planning_s=perf_counter()-start, fit='same capture' if widths is None else 'pinned',
         backend='cuda' if net.device.type == 'cuda' else 'cpu-eager-routing')
    ordered = ['padding', *arms]
    results = {arm: [] for arm in ordered}
    expected = None
    configure_arm(net, 'padding')
    try:
        for trial in range(repeat + 1):
            for arm in ordered if trial % 2 == 0 else reversed(ordered):
                report = timed(data, plan, arm)
                actual = (report['state_sha256'], report['metrics'], report['probe_sha256'],
                          report['parameter_sha256'], report['optimizer_sha256'])
                if expected is None:
                    expected = actual
                if actual != expected:
                    emit(trial=trial, exact=False, **report)
                    raise RuntimeError('Graph changed PPO metrics, model, AdamW or FP32 probe')
                emit(trial=trial, exact=True, **report)
                if trial:
                    results[arm].append(report)
    finally:
        net.configure_indexing('dense')
    for arm, runs in results.items():
        emit(summary=arm, repeats=len(runs), median_setup_s=median(r['setup_s'] for r in runs),
             median_ppo_s=median(r['ppo_s'] for r in runs), median_total_s=median(r['total_s'] for r in runs),
             estimated_s_per_round_if_reused_four_times=median(r['ppo_s']+r['setup_s']/4 for r in runs),
             exact=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('run', type=Path)
    p.add_argument('--iteration', type=int, required=True)
    p.add_argument('--device', choices=('cpu', 'cuda'), required=True)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--runtime', default='bun')
    p.add_argument('--audit-workers', type=positive, required=True)
    p.add_argument('--games', type=positive)
    p.add_argument('--slots', type=positive, default=8)
    p.add_argument('--widths', type=positive, nargs='+')
    p.add_argument('--repeat', type=positive, default=2)
    p.add_argument('--arms', choices=OPTIONS, nargs='+', default=ARMS)
    opts = p.parse_args()
    opts.epochs = 2
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(capture(opts), slots=opts.slots, widths=opts.widths, repeat=opts.repeat, arms=opts.arms)
