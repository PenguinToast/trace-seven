"""Do both seats' pre-action forecasts help credit assignment on the E195c tapes?

Read the local output of paired_forecast.py. This is a training diagnostic.
The other seat's estimates are privileged information. Never use them in
the player. Uncertainty is conditional on one fixed self-play policy.
"""
import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))


@dataclass
class History:
    own: np.ndarray
    gap: np.ndarray
    age: np.ndarray
    norm: np.ndarray
    confidence: np.ndarray
    result: int


def histories(game):
    """Use the last strictly earlier forecast from the other seat.

    A forced prompt can supply a new forecast but never advances the
    voluntary decision clock. Fall back to the acting seat's estimate
    before the first opposing prompt. Never interpolate from the future.
    """
    rows = np.asarray(game['rows'], dtype=np.float64)
    win = game['win']
    if (type(win) is not int or win not in (0, 1) or rows.ndim != 2 or rows.shape[1] != 5
            or not np.isfinite(rows).all()):
        raise ValueError('Invalid game')
    seats, sizes, values, norm, confidence = rows.T
    if (set(seats) != {0, 1} or np.any(sizes < 1) or np.any(sizes != np.floor(sizes))
            or np.any(abs(values) > 1) or np.any((norm < 0) | (norm > 2.000001))
            or np.any((confidence < 1/sizes - 1e-6) | (confidence > 1.000001))):
        raise ValueError('Invalid forecasts or legal menus')
    ids = np.arange(len(rows))
    pair = []
    for side in (0, 1):
        active = (seats == side) & (sizes > 1)
        prev = np.maximum.accumulate(np.where(seats != side, ids, -1))[active]
        known = prev >= 0
        own = values[active]
        gap = np.zeros_like(own)
        gap[known] = -values[prev[known]] - own[known]
        age = np.where(known, ids[active] - prev, 0)
        pair.append(History(own, gap, age, norm[active], confidence[active], 1 if side == win else -1))
    return pair


def advantage(value, result):
    """Ordinary actor credit on the filtered voluntary decision clock."""
    future = result
    grad = np.empty_like(value, dtype=float)
    for i in range(len(value)-1, -1, -1):
        grad[i] = future - value[i]
        future = value[i] + .8 * grad[i]
    return grad


def fit(games):
    """Least squares on complete rotation zero, one fixed scalar per seat."""
    denominator = sum(g.gap @ g.gap for g in games)
    if denominator == 0:
        return 0.
    numerator = sum(g.gap @ (g.result-g.own) for g in games)
    return float(np.clip(numerator / denominator, 0., 1.))


def paired(counts, difference):
    """Deal-clustered normal interval for the choice-weighted difference."""
    if len(counts) < 2 or counts.sum() <= 0:
        raise ValueError('No replication for paired difference')
    avg = difference.sum() / counts.sum()
    error = (difference - avg * counts).std(ddof=1) / (len(counts)**.5 * counts.mean())
    return dict(delta=avg, paired95=[avg - 1.96*error, avg + 1.96*error])


def calibration(first, second):
    """Fit own-seat recalibration as a control for scale and bias errors."""
    def design(g):
        return np.column_stack((np.ones_like(g.own), g.own, g.gap))
    x = np.vstack([design(g) for g in first])
    y = np.concatenate([np.full_like(g.own, g.result) for g in first])
    own = np.linalg.lstsq(x[:, :2], y, rcond=None)[0]
    joint = np.linalg.lstsq(x, y, rcond=None)[0]
    records = []
    for g in second:
        features = design(g)
        preds = (g.own, features[:, :2] @ own, features @ joint)
        records.append([len(g.own), *(np.square(v.clip(-1, 1) - g.result).sum()/4 for v in preds)])
    counts, raw, single, both = np.array(records).T
    return dict(own=own.tolist(), joint=joint.tolist(), raw_brier=raw.sum()/counts.sum(),
                recalibrated_brier=single.sum()/counts.sum(), joint_brier=both.sum()/counts.sum(),
                recalibration=paired(counts, single-raw), extra_information=paired(counts, both-single))


def compare(games, weight):
    if not 0 <= weight <= 1:
        raise ValueError('Expected a convex combination')
    groups = {k: [] for k in ('all', 'recent', 'older', 'uncertain', 'near_certain')}
    sums = []
    for g in games:
        mixed = g.own + weight*g.gap
        base_error, mixed_error = [(v-g.result)**2/4 for v in (g.own, mixed)]
        # Replace only the baseline, or also the subsequent bootstraps.
        # Rewards, recorded log probabilities and actual moves stay fixed.
        a = advantage(g.own, g.result)
        b = a - weight*g.gap
        c = advantage(mixed, g.result)
        sums.append([len(a), (g.age > 0).sum(), *(g.norm @ (x*x) for x in (a, b, c)),
                     (a*b < 0).sum(), (a*c < 0).sum()])
        for name, mask in [('all', g.age >= 0), ('recent', g.age == 1), ('older', g.age > 1),
                           ('uncertain', g.confidence <= .99), ('near_certain', g.confidence > .99)]:
            groups[name].append([mask.sum(), base_error[mask].sum(), mixed_error[mask].sum()])
    report = {}
    for name, entries in groups.items():
        count, base, new = np.array(entries).T
        if count.sum():
            report[name] = dict(rows=int(count.sum()), own=base.sum()/count.sum(),
                                mixed=new.sum()/count.sum(), **paired(count, new-base))
    n, seen, a2, b2, c2, flip_b, flip_c = np.array(sums).sum(0)
    if a2 <= 0:
        raise ValueError('Missing actor signal')
    return dict(weight=weight, games=len(games), decisions=int(n), with_prior=int(seen), brier=report,
                baseline_only=dict(logit_energy_ratio=b2/a2, sign_changes=flip_b/n),
                both=dict(logit_energy_ratio=c2/a2, sign_changes=flip_c/n))


def rotations(folder):
    from paired_forecast import FIELDS, INPUTS, SOURCE
    from panel import digest
    rotations, files, version = [], [], None
    for i in range(2):
        path = folder / f'{i:04}.json'
        data = json.loads(path.read_bytes())
        proof = data['proof']
        if (data['fields'] != FIELDS or data['inputs'] != {p.as_posix(): v for p, v in INPUTS.items()}
                or (version is not None and data['versions'] != version)
                or Path(proof['workload']) != SOURCE / path.name
                or proof['complete'] != proof['games'] or proof['complete'] != len(data['games'])
                or proof['complete'] != 432 or proof['rows'] != sum(len(g['rows']) for g in data['games'])
                or any(proof[k] for k in ('unsupported', 'mismatched', 'regressions'))):
            raise ValueError('Incomplete or mismatched rotation')
        version = data['versions']
        files.append(digest(path))
        rotations.append(list(zip(*(histories(g) for g in data['games']), strict=True)))
    return files, rotations


def report(folder):
    files, data = rotations(folder)
    results = {}
    for name, first, second in zip(('corp', 'runner'), *data, strict=True):
        weight = fit(first)
        results[name] = dict(first_equal=compare(first, .5), second_equal=compare(second, .5),
                             second_fitted=compare(second, weight), calibration=calibration(first, second))
    return dict(inputs=files, seats=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
