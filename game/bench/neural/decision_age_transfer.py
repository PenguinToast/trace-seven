"""E1111. Does reducing late Runner actor weight improve transfer on held registrations?

Run decision_age_transfer.py E983_ATTEMPT with CUDA hidden from the operator
game directory. Use E1086's audited self-play batches, ordinary AdamW history,
held metrics and movement matching. This is an offline diagnostic only.
"""
import argparse
from copy import copy
import json
from pathlib import Path
import sys
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import trajectory_transfer as trajectory

exposure = trajectory.exposure
seat = trajectory.seat


def voluntary_clock(rows):
    """The current choice and all subsequent choices are excluded from its count."""
    active = np.array([row[1] > 1 for row in rows], dtype=bool)
    return active, active.cumsum()-active


def fit_weights(batches, seed):
    """Derive both arms solely on the sampled fit rows. No per-game length correction."""
    clocks = {}
    entries = []
    for batch in batches:
        for seq, start in batch:
            if seq.rows[0][4] != 1:
                continue
            key = id(seq)
            if key not in clocks:
                clocks[key] = voluntary_clock(seq.rows)
            active, prior = clocks[key]
            for index in np.flatnonzero(active[start:start+16])+start:
                entries.append((key, int(index), int(prior[index])))
    require(entries and len({(g, i) for g, i, _ in entries}) == len(entries),
            'Missing or duplicate voluntary Runner rows')
    t = np.array([v for _, _, v in entries])
    raw = 1/np.sqrt(1+t/128)
    scale = float(1/raw.mean())
    w = raw*scale
    placebo = np.random.default_rng(seed).permutation(w)
    require(np.isfinite(w).all() and (w > 0).all() and abs(w.mean()-1) < 1e-12,
            'Incorrect fit weight')
    # Actual lengths inform this descriptive check only, after weights are fixed.
    games = list(clocks)
    longest = set(sorted(games, key=lambda k: -clocks[k][0].sum())[:(len(games)+3)//4])
    long = np.array([g in longest for g, _, _ in entries])

    def summarize(weights):
        return dict(longest_quarter=float(weights[long].sum()/len(w)),
                    after_256=float(weights[t >= 256].sum()/len(w)))

    report = dict(rows=len(entries), games=len(games), scale=scale,
                  low=float(w.min()), high=float(w.max()), ess=float(1/(w @ w / len(w))),
                  ordinary=summarize(np.ones_like(w)), age=summarize(w), shuffle=summarize(placebo))
    keys = [(g, i) for g, i, _ in entries]
    return dict(age=dict(zip(keys, w, strict=True)), shuffle=dict(zip(keys, placebo, strict=True))), report


def reweight(batches, weights):
    """Positive scaling of PPO advantages leaves entropy, KL and all auxiliary targets alone."""
    copies = {}
    seen = set()
    result = []
    for batch in batches:
        changed = []
        for seq, start in batch:
            key = id(seq)
            if seq.rows[0][4] == 1:
                if key not in copies:
                    copies[key] = copy(seq)
                    copies[key].advantages = seq.advantages.copy()
                for i, row in enumerate(seq.rows[start:start+16], start):
                    if row[1] > 1:
                        require((key, i) not in seen and (key, i) in weights, 'Incomplete trial')
                        copies[key].advantages[i] *= weights[key, i]
                        seen.add((key, i))
                seq = copies[key]
            changed.append((seq, start))
        result.append(changed)
    require(len(seen) == len(weights), 'Weight outside fit rows')
    return result


def evaluate(net, learning, held, changes, *, arms=('age', 'shuffle')):
    ids = [g for b in held for g in exposure.targets(b)[3]]
    origin = exposure.evaluate(net, learning, held, torch.zeros_like(changes['ordinary']))
    control = exposure.evaluate(net, learning, held, changes['ordinary'], origin)
    target = float(control[:, 2].mean())
    require(target > 0, 'No ordinary movement')

    def summarize(rows):
        stats = exposure.outline(rows, ids)
        return dict(kl_ratio=float(rows[:, 2].mean()/target),
                    choices_micro=(1e6*np.array(stats['choice_mean'])).tolist(),
                    games_micro=(1e6*np.array(stats['game_mean'][:2])).tolist())

    report = dict(rows=len(ids), games=len(set(ids)), ordinary=summarize(control))
    for label in arms:
        def compare(scale):
            return exposure.evaluate(net, learning, held, changes[label]*scale, origin)
        raw, matched, scale = trajectory.step.match(compare, target)
        report[label] = dict(scale=scale, raw=summarize(raw), matched=summarize(matched))
    return report


def probe(job, net, state, archived, seqs, learning, penalty, seed, steps, passes, *, doc, halves):
    require(len(seqs) == 288 and list(map(len, halves)) == [72, 72] and len(state['state']) == 100,
            'Expected E1086 sample and optimizer')
    rng = np.random.default_rng(seed+1063)
    for fold, indices in enumerate(halves):
        fit = [seqs[2*i+s] for i in indices for s in range(2)]
        batches = list(learning.batches(fit, 16, 1024, rng, bucket=True))[:12]
        require(len(batches) == 12 and all(len(b) == 64 for b in batches), 'Short fit')
        weights, info = fit_weights(batches, 1111+2*seed+fold)
        changes, stats = {}, {}
        for arm in ('ordinary', 'age', 'shuffle'):
            sample = batches if arm == 'ordinary' else reweight(batches, weights[arm])
            delta, detail = trajectory.trajectory(net, state, learning, sample, 1.)
            changes[arm] = delta
            stats[arm] = dict(detail, cosine=seat.base.cosine(changes['ordinary'], delta))
        print(json.dumps(dict(job=job, fold=fold, fit=info, steps=stats), allow_nan=False), flush=True)
        differences = {arm: {} for arm in weights}
        for actor, role in enumerate(('corp', 'runner')):
            pool = [seqs[2*i+actor] for i in halves[1-fold]]
            require(all(seq.rows[0][4] == actor for seq in pool), 'Seat mismatch')
            held = list(learning.batches(pool, 16, 1024, rng, bucket=True))[:10]
            require(held and all(0 < len(b) <= 64 for b in held), 'Missing holdout')
            report = evaluate(net, learning, held, changes)
            for arm in differences:
                differences[arm][role] = (np.array(report[arm]['matched']['choices_micro'][:2])
                                          - report['ordinary']['choices_micro'][:2])
            print(json.dumps(dict(job=job, fold=fold, role=role, **report), allow_nan=False), flush=True)
        print(json.dumps(dict(job=job, fold=fold,
                              penalty_micro={k: trajectory.gains(v) for k, v in differences.items()}),
                         allow_nan=False), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--device', type=int, choices=(0, 1), help='Archived learner index')
    args = cli.parse_args()
    torch.set_num_interop_threads(1)
    with patch.object(exposure, 'probe', probe):
        exposure.run(args.attempt.absolute(), args.device)
