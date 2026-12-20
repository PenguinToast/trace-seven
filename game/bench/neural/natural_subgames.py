"""Do later Scratch decisions give an actor update that transfers to early play?

From game/ use python -B bench/neural/natural_subgames.py with one BLAS
thread. --check runs the synthetic boundary checks without the E588 archives.

Compare E752's diagonal gradients before and after the first 192 voluntary
choices across both seats. Each fit uses complete same-seat .8 GAE. Both
directions have unit RMS displacement on the fit fold's independent EARLY
draws. Score both against early signed outcomes minus pre-action values on
the other registration fold, swap, and pool per 1,000 early decisions.

This is an exploratory local derivative at one mature Scratch parent. Late
positions come from surviving games under that policy. This screen cannot
establish effects of restarting there, fresh initialization, or actual wins.
The paired intervals reflect registration sampling with fixed captures,
including the FP32 reconstruction of BF16 behavior used throughout E588.
"""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import menu_gradient as menu
from paired_credit import advantage
import reply_forecast as reply


SPLIT = 192
SEED = 818


def partition(data, seat, split=SPLIT):
    """Count both players' voluntary moves before selecting the learning seat."""
    keys, counts = np.unique(data['game'], return_counts=True)
    order = data['game'].argsort(kind='stable')
    require(split > 0 and len(keys) > 1 and (data['count'] > 1).all()
            and np.isin(data['seat'], (0, 1)).all(), 'Expected complete voluntary games')
    early = np.empty(len(order), dtype=bool)
    starts = np.repeat(counts.cumsum()-counts, counts)
    early[order] = np.arange(len(order))-starts < split
    ids = order[data['seat'][order] == seat]
    games, sizes = np.unique(data['game'][ids], return_counts=True)
    require(np.array_equal(keys, games), 'Missing seat')
    chosen, draw = menu.feature(data, ids, 'context')
    actor, later, terminal, metric, n = [], [], [], [], []
    for ix in np.split(np.arange(len(ids)), sizes.cumsum()[:-1]):
        rows = ids[ix]
        v, z = data['v'][rows].astype(float), data['z'][rows[0]]
        require(z in (-1, 1) and (data['z'][rows] == z).all() and (abs(v) <= 1).all(),
                'Invalid forecast or mixed outcomes')
        a = advantage(v, z)
        mask = early[rows]
        first = ix[mask]
        n.append(len(first))
        actor.append(a[mask] @ chosen[first])
        later.append(a[~mask] @ chosen[ix[~mask]])
        terminal.append((z-v[mask]) @ chosen[first])
        metric.append(draw[first].T @ draw[first])
    fit = menu.Fold(keys, np.array(n), np.stack(actor), np.stack(terminal), np.stack(metric))
    # Only the fitted direction changes. Keep the same early evaluation rows
    # and RMS scale population, including games with no later positions.
    return fit, replace(fit, actor=np.stack(later)), len(ids)-sum(n)


def summarize(values, sizes):
    pooled = values.sum(axis=(0, 1))/sizes.sum(axis=(0, 1))
    by_job = values[:, :, 0].sum(0)/sizes[:, :, 0].sum(0)
    by_fold = values[:, :, 0].sum(1)/sizes[:, :, 0].sum(1)
    return dict(mean=float(pooled[0]), paired95=np.quantile(pooled[1:], [.025, .975]).tolist(),
                test_folds=by_fold.tolist(), test_jobs=dict(zip(menu.PINS, by_job.tolist(), strict=True)))


def report():
    rng = np.random.default_rng(SEED)
    weights = []
    for i in (0, 1):
        n = len(reply.games(i))
        weights.append(np.vstack([np.ones(n), rng.multinomial(n, np.full(n, 1/n), size=menu.DRAWS)]))
    groups = [[[], []] for _ in reply.SIDES]
    games = reached = 0
    for job, pin in menu.PINS.items():
        lanes, _ = reply.read(job, reply.DEST/(job+'.npz'), pin)
        for i, data in enumerate(lanes):
            counts = np.unique(data['game'], return_counts=True)[1]
            games += len(counts)
            reached += int((counts > SPLIT).sum())
            for seat, folds in enumerate(groups):
                folds[i].append(partition(data, seat))
    result = dict(pins=menu.PINS, seed=SEED, draws=menu.DRAWS, split=SPLIT, games=games,
                  registrations=sum(len(w[0]) for w in weights), games_with_later_choices=reached)
    for name, folds in zip(reply.SIDES, groups, strict=True):
        sizes, before = menu.evaluate([[g[0] for g in fold] for fold in folds], weights)
        check, after = menu.evaluate([[g[1] for g in fold] for fold in folds], weights)
        require(np.array_equal(sizes, check), 'Early evaluation rows changed')
        a, b = before['terminal'], after['terminal']
        result[name] = dict(early_choices=int(sizes[:, :, 0].sum()),
                            later_choices=sum(g[2] for fold in folds for g in fold),
                            early=summarize(a, sizes), later=summarize(b, sizes),
                            later_minus_early=summarize(b-a, sizes))
    return result


def check_partition():
    # Interleaved games. In game 1 an opposing move occupies the last early
    # slot. Game 2 never reaches a later position and must remain in the fit.
    data = dict(game=np.array([1, 2, 1, 2, 1]), seat=np.array([0, 1, 1, 0, 0]),
                count=np.full(5, 2), v=np.array([.25, 0., 0., .5, -.5]),
                z=np.array([-1, -1, 1, 1, -1]), context=np.ones((5, 1)),
                chosen=np.array([[2.], [10.], [10.], [3.], [4.]]),
                draw=np.array([[5.], [10.], [10.], [6.], [100.]]))
    early, later, n = partition(data, 0, split=2)
    require(n == 1, 'Bad split')
    np.testing.assert_array_equal(early.sizes, [1, 1])
    np.testing.assert_allclose(early.actor[:, 0], [-2.3, 1.5])
    np.testing.assert_allclose(later.actor[:, 0], [-2., 0.])
    for fit in (early, later):
        np.testing.assert_allclose(fit.metric[:, 0, 0], [25., 36.])
        np.testing.assert_allclose(fit.terminal[:, 0], [-2.5, 1.5])
    data['count'][2] = 1
    with np.testing.assert_raises_regex(ValueError, 'voluntary'):
        partition(data, 0, split=2)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    if parser.parse_args().check:
        check_partition()
        print('Natural subgame checks passed')
    else:
        print(json.dumps(report(), allow_nan=False))
