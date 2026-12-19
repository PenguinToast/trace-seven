"""Measure the contribution of near-term value forecasts to actor credit.

From game/, use python -B bench/neural/bootstrap_alignment.py .neural/update-e510
after generating the four --stride 1 archives with update_transfer.py.
All measurements here are retrospective. Scores use pre-move FP32 estimates
of the original BF16 behavior, with the sibling update held fixed.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from paired_credit import advantage
from update_transfer import FIELDS, ORDERED, SOURCES


def series(rows, seat):
    """For each voluntary move, keep two future same-seat forecasts and the outcome.

    Pad both forecasts at terminal with the final result. Never filter the
    future by phase, probability of the chosen move, or which player wins.
    """
    live = rows[(rows[:, 1] == seat) & (rows[:, 2] > 1)]
    require(len(live) and len(np.unique(rows[:, 0])) == 1, 'Missing seat or mixed games')
    v, z = live[:, 5], live[:, 4]
    require(z[0] in (-1, 1) and (z == z[0]).all() and (abs(v) <= 1).all(), 'Invalid game or values')
    x = np.r_[v, z[0], z[0]]
    return np.column_stack((live[:, 0], live[:, 3], live[:, 8], v, x[1:-1], x[2:],
                            z, advantage(v, z[0]), np.arange(len(v))+2 < len(v)))


def load(folder, jobs):
    lanes, simulators = [], set()
    for job, archive in jobs.items():
        with np.load(folder/f'{job}-1.npz', allow_pickle=False) as data:
            require(data['job'].item() == job and data['archive'].item() == archive
                    and data['stride'].item() == 1 and tuple(data['fields']) == FIELDS, 'Wrong source')
            simulators.add(data['exe'].item())
            for name in ('lane0', 'lane1'):
                rows = data[name]
                require(rows.ndim == 2 and rows.shape[1] == len(FIELDS) and np.isfinite(rows).all(),
                        'Invalid policy records')
                ids, counts = np.unique(rows[:, 0], return_counts=True)
                require(np.array_equal(ids, np.arange(430)), 'Expected every nonlesson game')
                games = np.split(rows[rows[:, 0].argsort(kind='stable')], counts.cumsum()[:-1])
                lanes.append([np.concatenate([series(r, s) for r in games]) for s in (0, 1)])
    require(len(lanes) == 4 and len(simulators) == 1, 'Incomplete or mixed sample')
    return lanes


def credit(rows):
    """Project the TD terms on the same centered logit direction throughout.

    Ordinary GAE puts .20 on v1 and .16 on v2. A shift to v2 changes
    that to zero and .36. All later terms and the current baseline cancel.
    """
    _, _, d, v, first, second, z, a, _ = rows.T
    scale = 1000 * d
    shift = .2 * (second-first)
    return dict(td1=scale*(first-v), td2=scale*(second-first),
                current=scale*a, terminal=scale*(z-v), shifted=scale*(a+shift),
                current_minus_terminal=scale*(a+v-z), shift=scale*shift,
                shifted_minus_terminal=scale*(a+shift+v-z), sign_change=(a*(a+shift) < 0))


def losses(train, test):
    """Does each later value predict the result beyond the other on fresh games?"""
    def inputs(rows):
        v, first, second, z = rows[:, 3:7].T
        return np.column_stack((np.ones_like(v), v, first-v, second-v)), z-v

    x, y = inputs(train)
    features, _ = inputs(test)
    out = {}
    for name, cols in [('first', [0, 1, 2]), ('second', [0, 1, 3]), ('both', [0, 1, 2, 3])]:
        beta, _, rank, _ = np.linalg.lstsq(x[:, cols], y, rcond=None)
        require(rank == len(cols), 'Underdetermined calibration')
        value = (features[:, 1] + features[:, cols] @ beta).clip(-1, 1)
        out[name] = ((value-test[:, 6]) / 2)**2
    out['add_second'] = out['both'] - out['first']
    out['add_first'] = out['both'] - out['second']
    return out


def summarize(ids, metrics):
    """Resample entire games within each lane with common draws for all contrasts."""
    rng = np.random.default_rng(531)
    values = np.column_stack((np.ones(len(ids)), *metrics.values()))
    prefix = np.zeros((4*430, values.shape[1]))
    np.add.at(prefix, ids, values)
    lanes = prefix.reshape(4, 430, -1)
    require(np.all(lanes[:, :, 0].sum(1) > 0), 'Missing lane')
    weights = rng.multinomial(430, np.full(430, 1/430), size=(2500, 4))
    totals = prefix.sum(0)
    estimates = np.vstack((totals, lanes.sum(1), weights.reshape(2500, -1) @ prefix))
    require(np.all(estimates[:, 0] > 0), 'No choices in sample')
    estimates = estimates[:, 1:] / estimates[:, :1]
    result = dict(choices=int(totals[0]), games=int((prefix[:, 0] > 0).sum()))
    for k, row in zip(metrics, estimates.T, strict=True):
        result[k] = dict(mean=float(row[0]), lanes=row[1:5].tolist(),
                         paired95=np.quantile(row[5:], [.025, .975]).tolist())
    return result


def report(folder):
    samples = dict(ordered=load(folder, ORDERED), earlier=load(folder, SOURCES['cloud-curve-e398']))
    results = {}
    for seat, side in enumerate(('corp', 'runner')):
        def subset(lanes, phase):
            rows, ids = [], []
            for i, lane in enumerate(lanes):
                group = lane[seat]
                if phase is not None:
                    group = group[group[:, 1] == phase]
                rows.append(group)
                ids.append(group[:, 0].astype(int) + i*430)
            return np.concatenate(rows), np.concatenate(ids)

        for group, phase in [('all', None), ('action', 2), ('response', 6)]:
            batches = {name: subset(lanes, phase) for name, lanes in samples.items()}
            for name, (test, ids) in batches.items():
                train, = [rows for key, (rows, _) in batches.items() if key != name]
                # The actor comparison always includes terminal moves. The
                # additional predictive check excludes terminal padding to
                # distinguish new information from simply seeing the result.
                active = test[:, 8] == 1
                results[f'{name}_{side}_{group}'] = dict(
                    policy=summarize(ids, credit(test)),
                    forecast=summarize(ids, losses(train, test)),
                    two_live=summarize(ids[active], losses(train[train[:, 8] == 1], test[active])))
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
