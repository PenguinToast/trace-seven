"""Benchmark CUDA graph replay of PPO forward, loss and backward in isolation.

Start from one independently verified rollout. All arms replay the same
block order, including partial tails. Nothing is saved or published.
"""
import argparse
from collections import Counter
from copy import deepcopy
import math
import os
from pathlib import Path
from statistics import median
import sys
import time

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from learning import DEFAULT_MECHANICS_WEIGHT, batches, update
from model import STATE, CHANGES
from pack_bench import capture, emit, probe
from ppo_bench import state_digest
from resident import Resident


def shape(cache, blocks, board, actions):
    b, a, _, _ = map(max, zip(*(cache.shapes[cache.index[id(s), i]] for s, i in blocks)))
    return (len(blocks)*cache.length, (b+board-1)//board*board, (a+actions-1)//actions*actions)


def plan(cache, chunks, full, slots, board, actions):
    keys = [shape(cache, c, board, actions) for c in chunks]
    counts = Counter(k for k in keys if k[0] == full)
    chosen = sorted(counts, key=lambda k: (-counts[k], k))[:slots]
    return {k: chunks[keys.index(k)] for k in chosen}, [k if k in chosen else None for k in keys]


class Schedule:
    """One index transfer per frozen sequence of PPO batches, no change to shapes."""
    def __init__(self, cache, chunks):
        self.cache = cache
        self.chunks = tuple(tuple(c) for c in chunks)
        ids, sizes, self.shapes = [], [], []
        for chunk in self.chunks:
            batch = [cache.index[id(s), i] for s, i in chunk]
            if not batch:
                raise ValueError('Empty recurrent batch')
            b, a, _, _ = map(max, zip(*(cache.shapes[i] for i in batch)))
            self.shapes.append((b, a))
            sizes.append(len(batch))
            ids.extend(batch)
        self.ids = torch.as_tensor(ids, dtype=torch.long, device=cache.device).split(sizes)
        self.next = 0

    def gather(self, blocks, length, beliefs):
        i = self.next
        if (i >= len(self.chunks) or self.chunks[i] is not blocks
                or length != self.cache.length or beliefs):
            raise ValueError('Changed preloaded update order or supervision')
        self.next += 1
        return self.cache._gather(self.ids[i], *self.shapes[i], False)

    def readout_layout(self, blocks, width):
        return None


class Static:
    """Reusable views with exactly the strides of a padded Resident gather."""

    def __init__(self, key, batch):
        n, b, a = key
        (s, board, moves), *rest = batch
        if rest[-1] is not None:
            raise ValueError('Belief targets are excluded from these trials')
        split = STATE + b*board.size(2)
        matrix = s.new_empty(n, split + a*moves.size(2))
        inputs = matrix[:, :STATE], matrix[:, STATE:split].view(n, b, -1), matrix[:, split:].view(n, a, -1)
        self.data = (inputs, *(torch.empty_like(t) for t in rest[:-1]), None)
        self.fill(batch)

    def fill(self, batch):
        inputs, *rest = batch
        if rest[-1] is not None:
            raise ValueError('Unexpected belief labels')
        for dst, src in zip(self.data[0], inputs, strict=True):
            if dst.shape[0] != src.shape[0] or dst.shape[1] < src.shape[1] or dst.shape[2:] != src.shape[2:]:
                raise ValueError('Batch does not fit the static shape')
            dst[:, :src.size(1)].copy_(src)
            if dst.size(1) > src.size(1):
                dst[:, src.size(1):].zero_()
        for dst, src in zip(self.data[1:-1], rest[:-1], strict=True):
            if src.shape != dst.shape:
                raise ValueError('Incompatible recurrent batch')
            dst.copy_(src)

    def gather(self, blocks, length, beliefs):
        if len(blocks)*length != len(self.data[2]) or len(blocks) != len(self.data[1]) or beliefs:
            raise ValueError('Incompatible recurrent layout')
        return self.data

    def readout_layout(self, blocks, width):
        return None


def compute(model, opt, data, chunk, cfg, indices):
    return update(model, opt, chunk, cfg.length, True, cfg.bf16, cfg.entropy, cfg.kl_penalty,
                  beliefs=False, resident=data, backward_only=True, change_indices=indices,
                  mechanics_weight=getattr(cfg, 'mechanics_weight', DEFAULT_MECHANICS_WEIGHT))


class Replay:
    """Each graph owns its grad addresses. No optimizer mutation during warmup."""

    def __init__(self, model, opt, data, chunk, cfg, indices):
        self.data, self.indices = data, indices
        self.params = list(model.parameters())
        self.graph = torch.cuda.CUDAGraph()
        stream = torch.cuda.Stream()
        stream.wait_stream(torch.cuda.current_stream())
        with torch.cuda.stream(stream):
            for _ in range(3):
                compute(model, opt, data, chunk, cfg, indices)
            # Capturing with no previous gradients makes backward write
            # each buffer anew. It must never accumulate a prior batch.
            opt.zero_grad(set_to_none=True)
            with torch.cuda.graph(self.graph, stream=stream):
                self.metrics = compute(model, opt, data, chunk, cfg, indices)
            self.grads = [p.grad for p in self.params]
        torch.cuda.current_stream().wait_stream(stream)

    def run(self):
        # Other graphs or eager tail updates can replace or clear p.grad.
        for param, grad in zip(self.params, self.grads, strict=True):
            param.grad = grad
        self.graph.replay()
        return self.metrics


def finish(model, opt):
    torch.nn.utils.clip_grad_norm_(model.parameters(), 1., error_if_nonfinite=True)
    opt.step()


def clock(cuda):
    if cuda:
        torch.cuda.synchronize()
    return time.perf_counter()

def trial(net, initial_opt, cache, chunks, cfg, catalogue, keys, mode):
    model, opt = deepcopy((net, initial_opt))
    model.history.flatten_parameters()
    model.train()
    cuda = model.device.type == 'cuda'
    if cuda:
        torch.cuda.reset_peak_memory_stats()
    start = clock(cuda)
    indices = torch.as_tensor(CHANGES, device=model.device)
    buffers, graphs = {}, {}
    ordered = mode in ('preloaded', 'queued')
    if ordered:
        cache = Schedule(cache, chunks)
        chunks = cache.chunks
    elif mode != 'original':
        for key, example in catalogue.items():
            buffers[key] = Static(key, cache.gather(example, cfg.length, False))
            if mode == 'graph':
                graphs[key] = Replay(model, opt, buffers[key], example, cfg, indices)
    totals = torch.zeros((len(keys), 13), dtype=torch.float64, device=model.device)
    norms = totals.new_empty(len(keys), dtype=torch.float32) if mode == 'queued' else None
    setup = clock(cuda) - start
    begin = clock(cuda)
    for i, (key, chunk) in enumerate(zip(keys, chunks, strict=True)):
        if ordered:
            metrics = compute(model, opt, cache, chunk, cfg, indices)
            if norms is None:
                finish(model, opt)
            else:
                # Disposable benchmark copy only. Retain the same clipping
                # and AdamW steps, defer reading norms until the stream drains.
                norm = torch.nn.utils.clip_grad_norm_(model.parameters(), 1., error_if_nonfinite=False)
                norms[i].copy_(norm)
                opt.step()
        elif key not in buffers:
            metrics = update(model, opt, chunk, cfg.length, True, cfg.bf16,
                             cfg.entropy, cfg.kl_penalty, beliefs=False, resident=cache,
                             mechanics_weight=getattr(cfg, 'mechanics_weight', DEFAULT_MECHANICS_WEIGHT))
        else:
            buf = buffers[key]
            buf.fill(cache.gather(chunk, cfg.length, False))
            metrics = (graphs[key].run() if key in graphs else
                       compute(model, opt, buf, chunk, cfg, indices))
            finish(model, opt)
        totals[i].copy_(metrics)
    if norms is not None and not bool(torch.isfinite(norms).all()):
        raise RuntimeError('Invalid queued gradient norm, discard the benchmark copy')
    elapsed = clock(cuda)-begin
    peak = torch.cuda.max_memory_allocated()//2**20 if cuda else None
    # Compare every minibatch and both optimizer moments, even for parameters
    # whose gradient is None and therefore should have no optimizer state.
    stats = totals.cpu()
    def vector(values):
        return torch.cat([v.detach().flatten().cpu() for v in values])
    params = vector(model.parameters())
    moments = vector(t for p in model.parameters() for t in opt.state.get(p, {}).values() if torch.is_tensor(t))
    if ordered:
        cache = cache.cache
    output = probe(model, cache, cache.sequences)
    report = dict(mode=mode, setup_s=setup, elapsed_s=elapsed, total_s=setup+elapsed,
                  choices_s=float(stats[:, 0].sum())/elapsed, peak_mib=peak,
                  state=state_digest(model, opt))
    vectors = dict(metrics=stats, params=params, moments=moments, probe=output)
    return report, vectors


def compare(reference, trial):
    delta = {k: float((reference[k]-v).abs().max()) for k, v in trial.items()}
    if not all(map(math.isfinite, delta.values())):
        raise RuntimeError('Nonfinite state or minibatch')
    return delta


def benchmark(opts):
    net, optimizer, sequences, cfg = capture(opts)
    if not cfg.bucket or cfg.belief_mode != 'none' or getattr(cfg, 'runner_barrier', 0):
        raise ValueError('Expected ordinary bucketed PPO')
    cache = Resident(sequences, net.spec, cfg.length, net.device, beliefs=False)
    rng = np.random.default_rng(cfg.seed)
    chunks = [c for _ in range(cfg.epochs) for c in batches(sequences, cfg.length, cfg.batch, rng, bucket=True)]
    full = cfg.batch//cfg.length*cfg.length
    if opts.submission:
        catalogue, keys = {}, [None]*len(chunks)
        modes = ['original', 'preloaded', 'queued']
        emit(batches=len(keys), blocks=sum(map(len, chunks)), submission=True)
    else:
        catalogue, keys = plan(cache, chunks, full, opts.slots, opts.board, opts.actions)
        if not catalogue or len(keys)-keys.count(None) <= len(catalogue):
            raise ValueError('Need enough games to exercise replay with changed inputs')
        emit(batches=len(keys), covered=len(keys)-keys.count(None), shapes=list(catalogue))
        modes = ['original', 'padded'] + (['graph'] if cfg.device == 'cuda' else [])
    warm = {m: [] for m in modes}
    for i in range(opts.repeat+1):
        results = {}
        order = modes if i % 2 == 0 else reversed(modes)
        if opts.submission:
            shift = max(0, i - 1) % len(modes)
            order = modes[shift:] + modes[:shift]
        for mode in order:
            row, values = trial(net, optimizer, cache, chunks, cfg, catalogue, keys, mode)
            results[mode] = row, values
            if i:
                warm[mode].append(row['total_s' if opts.submission else 'elapsed_s'])
        for mode, (row, values) in results.items():
            ref = 'padded' if mode == 'graph' else 'original'
            delta = compare(results[ref][1], values)
            same = row['state'] == results[ref][0]['state'] and not any(delta.values())
            emit(trial=i, compared_to=ref, exact=same, max_abs=delta, **row)
            if opts.submission and not same:
                raise RuntimeError('Changing PPO submission changed the update')
            if mode == 'graph' and not same:
                raise RuntimeError('Graph replay changed the padded update. Do not enable in training.')
    elapsed = {k: median(v) for k, v in warm.items()}
    emit(warm_seconds=elapsed, speedup={m: elapsed['original']/t for m, t in elapsed.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, default=0)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    parser.add_argument('--exe', type=Path)
    parser.add_argument('--runtime')
    parser.add_argument('--epochs', type=positive, default=1)
    parser.add_argument('--audit-workers', type=positive)
    parser.add_argument('--submission', action='store_true',
                        help='Compare exact shapes with one-time index transfer and deferred norm checks')
    parser.add_argument('--slots', type=positive, default=2)
    parser.add_argument('--board', type=positive, default=16)
    parser.add_argument('--actions', type=positive, default=8)
    parser.add_argument('--repeat', type=positive, default=1)
    opts = parser.parse_args()
    if opts.iteration < 0:
        parser.error('Expected nonnegative iteration')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(opts)
