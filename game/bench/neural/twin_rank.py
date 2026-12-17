"""Cross-fit a linear per-seat value difference on frozen self-play twins.

A pair changes one move. The target is win(original) - win(alternate)
from the acting seat. Only final visible action representations at the fork
enter the regression. The calibrated policy term and residual are fitted
on other identity pairs against a different snapshot. Outcomes and hidden
information never enter the network. No PPO updates use these trajectories.
"""
import argparse
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path

import numpy as np


SEATS = ('corp', 'runner')
FOLDS = 4
PENALTY = 8.


@dataclass
class Data:
    family: np.ndarray
    lag: np.ndarray
    reached: np.ndarray
    changed: np.ndarray
    gap: np.ndarray
    x: np.ndarray
    y: np.ndarray


def fold(corp, runner):
    pair = json.dumps([corp, runner], separators=(',', ':')).encode()
    return int.from_bytes(hashlib.sha256(pair).digest()[:4], 'little') % FOLDS


def decode(archive):
    meta = json.loads(archive['metadata'].item())
    pairs = meta['pairs']
    parent, rivals = meta['checkpoint'], meta['opponents']
    ancestry = parent['teacher_free']
    if (meta['version'] != 1 or type(ancestry) is not bool or len(rivals) != 2
            or len({e['sha256'] for e in [parent, *rivals]}) != 3
            or any(e['teacher_free'] is not ancestry or e['games'] >= parent['games'] for e in rivals)):
        raise ValueError('Expected one lineage and two distinct earlier snapshots')
    x, logits, kinds, offsets = (archive[k] for k in ('features', 'logits', 'kinds', 'offsets'))
    if (not pairs or offsets.dtype.kind not in 'iu' or offsets.shape != (len(pairs)+1,)
            or offsets[0] != 0 or offsets[-1] != len(logits) or np.any(offsets[1:] < offsets[:-1])
            or x.shape != (len(logits), meta['width']) or logits.ndim != 1 or kinds.shape != logits.shape
            or not np.isfinite(x).all() or not np.isfinite(logits).all() or np.any(kinds <= 0)):
        raise ValueError('Invalid legal-menu archive')
    rows = {s: [] for s in SEATS}
    for j, p in enumerate(pairs):
        start, end = map(int, offsets[j:j+2])
        a, b, lag, actor = (p[k] for k in ('selected','alternate','lag','seat'))
        wins = p['winner'], p['alternate_winner']
        if (p['index'] != j or actor not in SEATS or any(w not in SEATS for w in wins)
                or lag not in (0, 1) or p['lag_sha256'] != rivals[lag]['sha256']
                or not p['corp'] or not p['runner']):
            raise ValueError('Changed opponent, missing identity or incomplete pair')
        if (not all(type(i) is int for i in (a,b))
                or end > start and (end-start < 2 or min(a,b) < 0 or max(a,b) >= end-start)
                or end == start and (a,b) != (-1,-1)
                or a == b and wins[0] != wins[1]):
            raise ValueError('Illegal intervention or unchanged game diverged')
        diff = x[start+a].astype(float) - x[start+b] if a != b else np.zeros(meta['width'])
        gap = float(logits[start+a]) - float(logits[start+b]) if a != b else 0.
        y = int(wins[0] == actor) - int(wins[1] == actor)
        rows[actor].append((fold(p['corp'], p['runner']), lag, start != end, a != b, gap, diff, y))
    if not all(rows.values()):
        raise ValueError('Both seats required')
    return meta, {s: Data(*(np.asarray(v) for v in zip(*data, strict=True))) for s,data in rows.items()}


def fit(data, train):
    # The tilt of the policy logits is a train-only nuisance parameter.
    # A zero intercept enforces exact antisymmetry on swapping the moves.
    take = train & data.changed
    if not take.any():
        raise ValueError('Training fold has no alternative actions')
    x, g, y = data.x[take], data.gap[take], data.y[take]
    slope = max(0., float((g @ y) / max(g @ g, 1e-12)))
    scale = float((x*x).sum()/len(y))
    residual = y - slope*g
    beta = np.linalg.solve(x.T@x + np.eye(x.shape[1]) * (PENALTY * max(scale, 1e-12)), x.T@residual)
    return slope, beta


def splits(data):
    for lag in (0, 1):
        for group in range(FOLDS):
            test = (data.lag == lag) & (data.family == group)
            if test.any():
                train = (data.lag != lag) & (data.family != group)
                yield train, test


def summary(data, anchor, score, mask):
    y = data.y[mask]
    # True selects the sampled move A, including ties and untouched games.
    sampled = np.ones_like(y, dtype=bool)
    policy = data.gap[mask] >= 0
    suggested = score[mask] >= 0
    compare = y != 0

    def correct(decision):
        return int(np.sum((decision == (y > 0)) & compare))

    def paired(decision, reference):
        # y is win(A) - win(B). Keep every scheduled pair in both rates.
        delta = (decision.astype(int) - reference.astype(int)) * y
        return dict(switches=int((decision != reference).sum()), winner_flips=int((delta != 0).sum()),
                    winner_flip_pct=float(100*(delta != 0).mean()), gains=int((delta > 0).sum()),
                    losses=int((delta < 0).sum()), paired_pp=float(100*delta.mean()))

    ranked = paired(suggested, policy)
    # Preserve the original screen fields. Top-level winner_flips counts A versus B.
    return dict(pairs=len(y), reached=int(data.reached[mask].sum()), changed=int(data.changed[mask].sum()),
                winner_flips=int(compare.sum()), winner_flip_pct=float(100*compare.mean()),
                policy_correct=correct(policy), fit_correct=correct(suggested),
                switches=ranked['switches'], gains=ranked['gains'], losses=ranked['losses'],
                paired_pp=ranked['paired_pp'], fit_vs_policy=ranked,
                policy_vs_sampled=paired(policy, sampled), fit_vs_sampled=paired(suggested, sampled),
                zero_mse=float(np.mean(y*y)),
                policy_mse=float(np.mean((y-anchor[mask])**2)), fit_mse=float(np.mean((y-score[mask])**2)))


def score_seat(data):
    anchor, score = np.zeros_like(data.gap), np.zeros_like(data.gap)
    covered = np.zeros_like(data.changed, dtype=int)
    for train, test in splits(data):
        slope, beta = fit(data, train)
        anchor[test] = slope * data.gap[test]
        score[test] = anchor[test] + data.x[test] @ beta
        covered[test] += 1
    if not np.all(covered == 1):
        raise ValueError('Pair must be scored exactly once')
    all_pairs = summary(data, anchor, score, covered == 1)
    by_lag = [summary(data, anchor, score, data.lag == lag) for lag in (0,1)]
    # Development screen only. The paired test compares two selected moves,
    # never a full game played by an updated policy.
    flag = (all_pairs['fit_mse'] < all_pairs['policy_mse'] and all_pairs['paired_pp'] > 0
            and all(r['paired_pp'] >= 0 for r in by_lag))
    return dict(overall=all_pairs, by_lag=by_lag, investigate=flag)


def run(path):
    with np.load(path, allow_pickle=False) as archive:
        meta, data = decode(archive)
    return dict(archive_sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                checkpoint=meta['checkpoint'], opponents=meta['opponents'], penalty=PENALTY,
                folds=FOLDS, seats={s: score_seat(d) for s,d in data.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', type=Path)
    print(json.dumps(run(parser.parse_args().archive), indent=2, allow_nan=False))
