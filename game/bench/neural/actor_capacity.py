"""Fit CUDA graph capacities on two audited rotations and evaluate on fresh rotations.

The cost counts dense linear layers and attention products in a compact-9
forward pass. No timing prediction. The theoretical capacity budget bounds
the number of distinct captures and their combined row, board and menu slots.
It does not bound the CUDA allocator or actual VRAM.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from inference import bucket, SIZES, COMPACT_SIZES


DEFAULT = sorted([(n, 160, 32) for n in COMPACT_SIZES if n <= 384]
                 + [(n, 192, 64) for n in SIZES if n <= 384])
# Preserve a fast small tail and bounded fallbacks for every supported input.
KEEP = {(1, 160, 32), (16, 192, 64), (64, 192, 64), (192, 192, 64), (384, 192, 64)}


def macs(frame, tokens=8):
    """Dense MACs excluding the batch-independent catalogue and elementwise work."""
    n, b, a = frame
    w, t = 192, tokens
    # Project both feature tables, send and receive, and compute beliefs.
    board = b * (28*w + 2*w*(w//4) + w*(w//2) + w//2)
    # Source, target and numeric move features. Read out the previous action.
    moves = a * (2*w*w + 32*w) + b*w + w*w
    # Two cross blocks, one self block. Query, output and two FF layers
    # cost 10wÂ² per query. K and V cost 2wÂ² per source. QK and AV cost 2w.
    def block(q, k):
        return (10*q + 2*k)*w*w + 2*q*k*w
    backbone = 2*block(t, b+a) + block(t, t)
    # State, GRU, context, value, action readout and policy head.
    heads = 48*w + 9*w*w + 2*w + block(a, t) + a*(w*w + 2*w)
    return n * (board + moves + backbone + heads)


def capacity(shape):
    n, b, a = shape
    return n, n*b, n*a


def budget(plan):
    return tuple(map(sum, zip(*(capacity(s) for s in plan))))


def select(plan, n, board, actions):
    """Only the intended compact 384-slot worker uses this experimental plan."""
    if n > 384 or board > 192 or actions > 64:
        return bucket(n, board, actions, compact=True)
    return next(s for s in plan if n <= s[0] and board <= s[1] and actions <= s[2])


def fit(frames):
    """Start from stock. Swap a single capture at a time for a strict improvement."""
    counts = Counter((n, b, a) for n, b, a, *_ in frames if b <= 192 and a <= 64)
    require(counts and all(1 <= n <= 384 and min(b, a) >= 1 for n, b, a in counts), 'Bad fit data')
    shapes = np.array(list(counts), dtype=np.int64)
    weights = np.array(list(counts.values()), dtype=np.int64)
    candidates = sorted(set(DEFAULT) | {(n, b, a) for n in (1, 4, 8, 16, *range(32, 385, 32))
                                         for b in range(80, 193, 16) for a in range(8, 65, 8)})
    used = [candidates.index(c) for c in DEFAULT]
    slots = np.array([capacity(c) for c in candidates])
    limit = np.array(budget(DEFAULT))
    # With a permanent 384 x 192 x 64 fallback, one of the remaining
    # entries can always serve the input after a permitted removal.
    inf = macs((384, 192, 64)) + 1
    allowed = (np.array(candidates)[:, None, :] >= shapes).all(-1)
    cost = np.where(allowed, np.array([macs(c) for c in candidates])[:, None], inf)
    while True:
        cap = slots[used].sum(0)
        current = cost[used].min(0)
        best = (int(current @ weights), None)
        for j, old in enumerate(used):
            if candidates[old] in KEEP:
                continue
            ids, = np.nonzero((cap - slots[old] + slots <= limit).all(-1))
            others = cost[used[:j] + used[j+1:]].min(0)
            trial = np.minimum(others, cost[ids]) @ weights
            i = int(trial.argmin())
            if trial[i] < best[0]:
                best = int(trial[i]), (j, int(ids[i]))
        if best[1] is None:
            break
        j, candidate = best[1]
        used[j] = candidate
    plan = sorted({candidates[i] for i in used}, key=lambda s: (macs(s), s))
    require(KEEP <= set(plan) and len(plan) <= len(DEFAULT)
            and all(x <= y for x, y in zip(budget(plan), limit)), 'Exceeded capture budget')
    return plan


def compare(record, plan):
    frames = record['frames']
    require(record['proof']['complete'] == 432 and sum(x[0] for x in frames) == record['proof']['rows']
            and all(1 <= n <= 384 and b > 0 and a > 0 and n <= sb <= n*b and n <= sa <= n*a
                    for n, b, a, sb, sa in frames), 'Incomplete capture')
    raw = [(n, b, a) for n, b, a, *_ in frames]
    original = [bucket(*f, compact=True) for f in raw]
    changed = [select(plan, *f) for f in raw]
    require(all((c is None) == (s is None) and
                (c is None or all(i <= j for i, j in zip(f, c)))
                for f, c, s in zip(raw, changed, original)), 'Unsupported frame or truncated observation')

    def totals(keys):
        work = [key or f for key, f in zip(keys, raw)]
        rows, boards, moves = budget(work)
        return dict(graphs=len(set(keys)-{None}), rows=rows, board=boards, moves=moves,
                    macs=sum(map(macs, work)))
    return dict(marker=record['marker'], frames=len(raw), dynamic=original.count(None),
                rows=sum(x[0] for x in frames), live_board=sum(x[3] for x in frames),
                live_moves=sum(x[4] for x in frames), stock=totals(original), fitted=totals(changed))


def report(data):
    records = data['records']
    require(len(records) >= 4 and len(set(r['workload'] for r in records)) == len(records),
            'Use two fit rotations and at least two separate test rotations')
    plan = fit(records[0]['frames'] + records[1]['frames'])
    rows = [compare(r, plan) for r in records]
    return dict(exe=data['exe'], plan=plan, stock_capacity=budget(DEFAULT), capacity=budget(plan),
                fit=rows[:2], held=rows[2:])


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('path', type=Path)
    args = p.parse_args()
    print(json.dumps(report(json.loads(args.path.read_bytes())), allow_nan=False))
