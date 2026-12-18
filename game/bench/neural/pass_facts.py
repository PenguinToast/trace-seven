"""Can a skipped Continue leave an explicit fact without a neural update?

Replay the same public prompts with and without bypass. Cross the two
encoders' own last-action records and run observations. Every treatment
omits exactly the same GRU steps and has its own continuing hidden state.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from distill import epoch
from input_probe import parts, replay
from memory_drift import fingerprint
from model import load, schema
from panel import digest
from restore import frames, prepare, restored


GROUPS = ('skip', 'last', 'history', 'explicit')


def split_rows(skip, seen):
    """Choose zone 22 independently of run counters. Reject any other change."""
    if skip.skip or seen.skip or not np.array_equal(skip.full, seen.full):
        raise ValueError('Different retained prompts')
    a, b = skip.small, seen.small
    prev = []
    for src in (a, b):
        _, board, _ = parts(src)
        prior = board[board[:, 1] == 22]
        if len(prior) > 1 or prior[:, 20:22].any():
            raise ValueError('Invalid last action')
        prev.append(prior)

    def replace(src, last):
        _, board, menu = parts(src)
        before = board[board[:, 1] <= 18]
        after = board[(board[:, 1] > 18) & (board[:, 1] != 22)]
        if (after[:, 1] != 24).any() or (after[:, 20:22] > len(before)).any():
            raise ValueError('Unexpected compact suffix')
        pieces = np.concatenate((before, last, after))
        result = np.concatenate((src[:52], pieces.ravel(), menu.ravel(),
                                 np.full(len(pieces), -1, dtype=np.int16)))
        result[0] = len(pieces)
        return result

    if not np.array_equal(replace(a, prev[0]), a) or not np.array_equal(replace(b, prev[1]), b):
        raise ValueError('Noncanonical last action layout')
    last, history = replace(a, prev[1]), replace(b, prev[0])
    # The only remaining differences can be Runner observations on a
    # server (visits, success) or root (public age). Check cell by cell.
    check = history.copy()
    board = parts(check)[1]
    other = parts(a)[1]
    if a[4] == 1 and board.shape == other.shape:
        for zone, columns in ((14, slice(16, 18)), (16, slice(17, 18))):
            mask = board[:, 1] == zone
            board[mask, columns] = other[mask, columns]
    if not np.array_equal(a, check):
        raise ValueError('Unexplained observation difference')
    return dict(skip=a, last=last, history=history, explicit=b)


def treatments(data, complete):
    out = {k: [] for k in GROUPS}
    tally = Counter()
    if len(data) != len(complete):
        raise ValueError('Missing seats')
    for history, (_, pairs) in zip(data, sorted(complete.items())):
        seen = [f for f in frames(pairs) if not (f.full[1] == 1 and parts(f.full)[2][0, 1] == 12)]
        kept = [f for block, _, _ in history for f in block if not f.skip]
        if len(seen) != len(kept):
            raise ValueError('Different bypass coverage')
        cross = [split_rows(a, b) for a, b in zip(kept, seen)]
        start = 0
        for k in GROUPS:
            out[k].append([])
        for rows, logits, value in restored(history, 'compact'):
            batch = cross[start:start + len(rows)]
            for k in GROUPS:
                out[k][-1].append(([t[k] for t in batch], logits, value))
            for t in batch:
                seat = ('corp', 'runner')[t['skip'][4]]
                tally[seat + '_rows'] += 1
                for k in ('last', 'history'):
                    tally[seat + '_' + k] += int(not np.array_equal(t[k], t['skip']))
            start += len(rows)
        if start != len(cross):
            raise ValueError('Incomplete replay')
    return out, tally


@torch.inference_mode()
def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    files = fingerprint(args.trace, args.checkpoint)
    net, _ = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    net.eval().requires_grad_(False)
    skip = replay(argparse.Namespace(**vars(args), forced_passes=True))
    seen = replay(args)
    if skip.keys() != seen.keys():
        raise ValueError('Different deals')
    data, counts = prepare(net, skip, True)
    groups, changes = treatments(data, seen)
    result = {k: epoch(net, histories) for k, histories in groups.items()}
    if files != fingerprint(args.trace, args.checkpoint):
        raise ValueError('Replay inputs changed')
    print(json.dumps(dict(**files, experiment=digest(Path(__file__)), games=args.games, counts=counts,
                          changes=changes, groups=result, torch=str(torch.__version__))), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trace', type=Path)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--games', type=int, default=12)
    p.add_argument('--runtime', default='bun')
    p.set_defaults(access_links=True)
    run(p.parse_args())
