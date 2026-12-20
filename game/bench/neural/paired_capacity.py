"""Fit and check fixed paired inference capacities on four audited E610 tapes.

From game/ with CPU Torch and one BLAS thread:
python -IB bench/neural/paired_capacity.py
python -IB bench/neural/paired_capacity.py --check a --stride 8
python -IB bench/neural/paired_capacity.py --check b --stride 8

MACs follow actor_capacity.py. They exclude the per-forward catalogue, copies,
indexing, scalar work and the extra launches inside mixed graphs.
"""
import argparse
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_capacity import DEFAULT, budget, macs
from actor_speed import Census, OrderedForward
from dual_report import digest, require
from inference import bucket
from merge_queries import errors
from native_replay import replay
import opening_tapes
from paired_shape import HEADER, PLAN, PairedForward, cost, groups, route
from queue_streams import WINDOWS
from span_parents import PARENTS


EXE = Path('.neural/phase-e556/trace7-sim.exe')
SMALL = ((128, 16), (144, 16), (128, 24), (144, 24))
INITIAL = [(n, b, a, 0) for n, b, a in DEFAULT if b == 160] + [
    (0, 160, 32, n) for n, b, a in DEFAULT if b == 192]


def fit(frames):
    """Greedy one-swap search. Preserve row, board and action capture budgets."""
    keys = INITIAL + [(n-k, b, a, k) for n in (64, 96, 128, 160, 192, 224, 256, 320, 384)
                      for k in (0, 8, 16, 32, 64) if k < n for b, a in SMALL]
    options = [*SMALL, (160, 32)]
    sizes = [budget(groups(key)) for key in keys]
    works = np.array([cost(key) for key in keys], dtype=np.int64)
    require(frames and sum(frames.values()) < 10000, 'Invalid fit sample')
    allowed = np.array([[n <= c+k and overflow[options.index((b, a))] <= k
                         for n, *overflow in frames] for c, b, a, k in keys])
    table = np.where(allowed, works[:, None], works.max()+1)
    weights = np.array(list(frames.values()), dtype=np.int64)
    plan = list(range(len(INITIAL)))
    limits = budget(DEFAULT)
    while True:
        totals = np.sum([sizes[i] for i in plan], axis=0)
        best = (int(table[plan].min(0) @ weights), None)
        for i, previous in enumerate(plan):
            if keys[previous] in (INITIAL[0], INITIAL[-1]):
                continue
            feasible, = np.nonzero((totals - sizes[previous] + sizes <= limits).all(1))
            other = table[plan[:i]+plan[i+1:]].min(0)
            scores = np.minimum(table[feasible], other) @ weights
            j = int(scores.argmin())
            if scores[j] < best[0]:
                best = int(scores[j]), (i, int(feasible[j]))
        if best[1] is None:
            return tuple(keys[i] for i in plan)
        i, j = best[1]
        plan[i] = j


def policy(arm):
    from model import load
    raw = (Path('.neural/choice-e570')/(arm+'.pt')).read_bytes()
    require(digest(raw) == PARENTS['span-'+arm]['checkpoint'], 'Incorrect E475 checkpoint')
    spec = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')['schema']
    net, data = load(BytesIO(raw), spec, 'cpu')
    require(data['metadata']['teacher_free'] is True and spec['profile'] == 'manual-compact-9-pass'
            and net.config == dict(width=192, depth=3, mechanics=True), 'Wrong Scratch policy')
    return net.eval().requires_grad_(False)


def run(arm, lane, observe):
    path, ids = opening_tapes.load(arm, lane)
    require(json.loads(path.read_bytes())['parallel'] == 384 and digest(EXE.read_bytes()) == WINDOWS,
            'Wrong parallelism or simulator')
    proof = replay(path, EXE, observe=observe)
    require(proof['complete'] == 432 and not proof['recovered']
            and (path, ids) == opening_tapes.load(arm, lane), 'Incomplete or changed replay')
    return dict(games=432, steps=proof['steps'], rows=proof['rows'], marker=opening_tapes.MARKERS[arm, lane])


def capacity(arm, lane, sample=None):
    census = Census(policy(arm), 432)
    counts = Counter()
    calls = Counter()
    stock, changed = [], []

    def observe(frame):
        widths = [HEADER.unpack_from(x['row'])[:2] for x in frame]
        n = len(widths)
        raw = (n, *map(max, zip(*widths)))
        ordinary = bucket(*raw, compact=True)
        stock.append(ordinary or raw)
        before = census.counts['ordered']
        census._pack(frame, [x['i']*2 + (x['side'] == 'runner') for x in frame])
        if census.counts['ordered'] == before:
            counts['dynamic' if ordinary is None else 'wide'] += 1
            changed.append(stock[-1])
            return
        if sample is not None:
            sample[(n, *(sum(x > b or y > a for x, y in widths)
                         for b, a in (*SMALL, (160, 32))))] += 1
        key, ids = route(widths)
        require(sorted(i for part in ids for i in part) == list(range(n)), 'Lost actor seat')
        for (m, b, a), part in zip(groups(key), ids, strict=True):
            require(len(part) <= m and all(widths[i][0] <= b and widths[i][1] <= a for i in part),
                    'Truncated actor input')
        changed.extend(groups(key))
        calls[key] += 1
        if len(ids) == 2:
            counts.update(mixed_frames=1, mixed_rows=n, full_slots_used=len(ids[1]))

    proof = run(arm, lane, observe)
    require(census.counts['observations'] == proof['rows'], 'Missing rows')
    original, paired = sum(map(macs, stock)), sum(map(macs, changed))
    return dict(**proof, frames=len(stock), **counts, calls=[calls[key] for key in PLAN],
                stock=(*budget(stock), original), paired=(*budget(changed), paired),
                saved_pct=100*(1-paired/original))


def report():
    frames = Counter()
    train = [capacity(arm, 0, frames) for arm in 'ab']
    require(fit(frames) == PLAN, 'Fitted plan changed')
    held = [capacity(arm, 1) for arm in 'ab']
    return dict(simulator=WINDOWS, plan=PLAN, stock=budget(DEFAULT),
                paired=budget([s for key in PLAN for s in groups(key)]), fit=train, held=held)


def compare(arm, stride, prefix):
    """Verify the full tape, score complete sampled histories and an optional full prefix."""
    require(1 <= stride <= 10 and prefix >= 0, 'Expected enough rows to exercise the paired route')
    net = policy(arm)
    actors = OrderedForward(net, 432), PairedForward(net, 432)
    metrics = []
    hidden = 0.

    def observe(frame):
        nonlocal hidden
        batch = frame if len(metrics) < prefix else [x for x in frame if x['i'] % stride == 0]
        if not batch:
            return
        result = [a.step(batch, bf16=False) for a in actors]
        delta = float((actors[0]._history - actors[1]._history).abs().max())
        require(np.isfinite(delta), 'Nonfinite recurrent state')
        hidden = max(hidden, delta)
        metrics.append(errors(*[(logits.numpy(), value.numpy()) for logits, value, *_ in result],
                              [HEADER.unpack_from(x['row'])[1] for x in batch]))

    proof = run(arm, 1, observe)
    rows = np.concatenate(metrics)
    calls = actors[1].fast.coverage
    require(np.isfinite(rows).all() and hidden <= 1e-4 and rows[:, 1].max() <= 1e-4
            and rows[:, 3].max() <= 1e-8 and len(metrics) >= prefix
            and any(len(groups(k)) == 2 for k in calls), 'Failed FP32 parity or incomplete coverage')
    return dict(proof=proof, stride=stride, full_prefix=prefix, complete_histories=len(range(0, 432, stride)),
                rows=len(rows), frames=len(metrics), calls=[calls[key] for key in PLAN],
                flips=int(rows[:, 2].sum()), max_tv=float(rows[:, 1].max()), max_hidden=hidden,
                max_value=float(rows[:, 3].max()**.5))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', choices=('a', 'b'))
    parser.add_argument('--stride', type=int, default=8)
    parser.add_argument('--prefix', type=int, default=12)
    args = parser.parse_args()
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    with torch.inference_mode():
        result = compare(args.check, args.stride, args.prefix) if args.check else report()
        print(json.dumps(result, allow_nan=False))
