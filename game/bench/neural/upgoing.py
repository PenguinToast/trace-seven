"""Measure how far an upgoing return would carry the existing seat's credit.

Use the frozen behavior value to estimate the one-step Q of the NEXT
voluntary action. The clock advances neither at singleton prompts nor at
opponent decisions. Input games were independently verified against TS.
This diagnostic changes no training weights or actor targets.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from model import CATALOG
from seat_grad import frozen_sample


def returns(values, result):
    """Return an advantage and number of voluntary actions to the bootstrap or terminal."""
    if result not in (-1, 1) or any(not -1 <= v <= 1 for v in values):
        raise ValueError('Expected bounded win margins and a complete game')
    advantage = np.empty(len(values), dtype=np.float64)
    spans = np.empty(len(values), dtype=np.int64)
    target = next_value = result
    span = 1
    for j in reversed(range(len(values))):
        current = float(values[j])
        advantage[j], spans[j] = target - current, span
        if next_value >= current:
            span += 1
        else:
            target, span = current, 1
        next_value = current
    return advantage, spans


def installation_paths(seq, indices, main, programs):
    """First later basic run in this or next turn with the added program visible.

    Count the first later main decision outside the run as the end, or
    terminal if there isn't one. Include only confirmed extra rig copies.
    """
    def copies(row, card):
        board = row[52:52+32*int(row[0])].reshape(-1, 32)
        return int(np.count_nonzero((board[:, 0] == card) & (board[:, 1] == 13)))

    choices = []
    for i in np.flatnonzero(main):
        row = seq.rows[indices[i]]
        if row[4] != 1 or row[28]:
            continue
        at = 52 + 32 * int(row[0]) + 36 * int(row[2])
        choices.append((int(i), row, int(row[at]), int(row[at+1])))
    for n, (start, row, card, kind) in enumerate(choices):
        if kind != 4 or card not in programs:
            continue
        for m in range(n+1, len(choices)):
            run, later, _, action = choices[m]
            if int(later[6])-int(row[6]) > 1:
                break
            if action == 3:
                if copies(later, card) > copies(row, card):
                    end = choices[m+1][0] if m+1 < len(choices) else len(indices)
                    yield start, run, end
                break


def measure(seats, programs=None):
    data, paths = [], []
    for seq in seats:
        indices = [j for j, row in enumerate(seq.rows) if row[1] > 1]
        if not indices:
            continue
        old = [seq.behavior[j][1] for j in indices]
        up, spans = returns(old, seq.result)
        main = np.array([seq.rows[j][4] == seq.rows[j][5] and seq.rows[j][7] == 2 for j in indices])
        # For the same main move, how much weight survives to the next
        # main action (or terminal if no main action follows)?
        gap = np.diff(np.append(np.flatnonzero(main), len(indices)))
        data.append((seq.advantages[indices], up, spans, main, gap))
        if programs:
            for start, run, end in installation_paths(seq, indices, main, programs):
                paths.append((run-start, end-start, spans[start]))
    if not data:
        raise ValueError('No voluntary decisions')
    gae, up, spans, main, gaps = [np.concatenate(v) for v in zip(*data, strict=True)]
    stats = {}
    for k, m in [('all', np.ones(len(gae), dtype=bool)), ('main', main)]:
        if not m.any():
            continue
        x, y = gae[m].astype(np.float64), up[m]
        length = float(np.linalg.norm(x) * np.linalg.norm(y))
        stats[k] = dict(count=len(y), mean_span=float(spans[m].mean()),
                        median_span=float(np.median(spans[m])), span_ge_5=float((spans[m] >= 5).mean()),
                        cosine=float(x @ y / length) if length else None,
                        sign_flip=float((x*y < 0).mean()), gae_mean=float(x.mean()), up_mean=float(y.mean()),
                        gae_rms=float(np.sqrt(np.mean(x*x))), up_rms=float(np.sqrt(np.mean(y*y))))
    if len(gaps):
        # At distance 1 both methods include the next value. GAE's
        # direct weight at or beyond distance d is lambda**(d-1).
        for k, mask in [('any', gaps >= 1), ('delayed', gaps >= 5)]:
            if mask.any():
                stats[k] = dict(main=int(mask.sum()), gae=float((.8**(gaps[mask]-1)).mean()),
                                up=float((spans[main][mask] >= gaps[mask]).mean()))
    if paths:
        before, after, limits = np.asarray(paths).T
        for name, distance in [('program_to_run', before), ('program_to_next_main_after_run', after)]:
            stats[name] = dict(pairs=len(paths), median=float(np.median(distance)),
                               gae=float((.8**(distance-1)).mean()), up=float((limits >= distance).mean()))
    return stats


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('lanes', nargs='+', type=Path)
    p.add_argument('--runtime', required=True)
    p.add_argument('--games', type=positive, default=48)
    p.add_argument('--seed', type=int, default=17)
    args = p.parse_args()
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    for folder in args.lanes:
        net, sample, settings, ids = frozen_sample(folder, args.games, args.seed, args.runtime)
        programs = {c['id'] for c in json.loads(CATALOG.read_bytes()) if c['type'] == 'program'}
        codes = {i for i, key in enumerate(net.spec['cardIds'], 1) if key in programs}
        if not codes:
            raise ValueError('Could not identify program rows')
        print(json.dumps(dict(lane=folder.name, checkpoint=settings.checkpoint_sha256,
                              profile=settings.profile, seed=args.seed, deals=ids,
                              corp=measure([pair[0] for pair in sample.values()]),
                              runner=measure([pair[1] for pair in sample.values()], codes)), allow_nan=False), flush=True)
