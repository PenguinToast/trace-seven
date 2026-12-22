"""E1262. Predict the downstream differences between two Runner actions.

Use plan_actions_score.py .neural SHA0 SHA1 SHA2 SHA3 from operator game/.
One CPU BLAS thread. Paired counts and wins are labels, never play inputs.
"""
from argparse import ArgumentParser
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require


def ridge(x, y):
    gram = x.T @ x
    penalty = np.trace(gram)/16
    require(np.isfinite(penalty) and penalty > 0, 'Degenerate training features')
    return np.linalg.solve(gram + penalty*np.eye(len(gram)), x.T @ y)


def directions(x, forecast, width=4):
    """Retain dimensions explaining the most fitted follow-through variance."""
    _, singular, right = np.linalg.svd(x @ forecast, full_matrices=False)
    require(0 < width <= len(singular) and singular[width-1] > 1e-10*singular[0],
            'Too few independent response directions')
    return np.linalg.qr(forecast @ right[:width].T, mode='reduced')[0]


def contrast(kinds, width):
    require(kinds.ndim == 2 and kinds.shape[1] == 2 and np.issubdtype(kinds.dtype, np.integer)
            and (kinds >= 0).all() and (kinds < width).all(), 'Invalid action kind')
    return np.eye(width)[kinds[:, 0]] - np.eye(width)[kinds[:, 1]]


def predict(x, k, y, z, query, types, *, rank=4):
    """Training outcomes are supplied only for the fit rows. No test labels."""
    require(y.ndim == 3 and y.shape[1:] == (2, k.shape[1])
            and len(x) == len(y) == len(k) and z.shape == (len(x),)
            and query.shape == (len(types), x.shape[1]) and types.shape[1] == k.shape[1]
            and all(np.isfinite(a).all() for a in (x, k, y, z, query, types)), 'Invalid training table')
    # The type design is singular by construction, including same-type pairs.
    pinv = np.linalg.pinv(k, rcond=1e-10)
    coefficient = pinv @ x
    residual = x - k @ coefficient
    held = query - types @ coefficient
    baseline, extended = [], []
    for target in y.transpose(1, 0, 2):
        ref = pinv @ target
        forecast = ridge(residual, target - k @ ref)
        baseline.append(types @ ref)
        extended.append(baseline[-1] + held @ forecast)
    # The second horizon is the following round. Learn this basis without wins.
    basis = directions(residual, forecast, rank)
    pca = np.linalg.svd(residual, full_matrices=False)[2][:rank].T
    ref = pinv @ z
    delta = z - k @ ref

    def select(projection):
        return types @ ref + (held @ projection) @ ridge(residual @ projection, delta)

    scores = dict(terminal=query @ ridge(x, z), kind=types @ ref,
                  unrestricted=types @ ref + held @ ridge(residual, delta),
                  plan=select(basis), variance=select(pca))
    return np.stack(baseline, axis=1), np.stack(extended, axis=1), scores


class Paired:
    """Draw the registration, retaining its four siblings even for subsets."""
    def __init__(self, ids, slots):
        keys, groups = np.unique(ids, return_inverse=True)
        require(len(keys) == 144 and np.array_equal(keys, np.arange(0,430,3))
                and all(np.array_equal(ids[slots == i], keys) for i in range(4)) and len(groups) == 576,
                'Changed paired registration groups')
        self.slots, self.groups = slots, groups
        self.draws = np.random.default_rng(1262).multinomial(144, np.full(144, 1/144), size=10000)

    def estimate(self, change, keep):
        require(change.shape == keep.shape == self.slots.shape and keep.dtype == bool and keep.any()
                and np.isfinite(change).all(), 'Invalid paired estimate')
        counts = np.bincount(self.groups[keep], minlength=144)
        sums = np.bincount(self.groups[keep], weights=change[keep], minlength=144)
        weights = self.draws @ counts
        require((weights > 0).all(), 'Sparse conditional sample')
        boot = (self.draws @ sums)/weights
        return dict(mean=float(sums.sum()/counts.sum()), interval95=np.quantile(boot, [.025,.975]).tolist(),
                    by_learner=[float(change[keep & (self.slots == i)].mean()) for i in range(4)])


def losses(pair, keep, target, ref, extended, *, kinds=None):
    use = np.ones(target.shape, dtype=bool)
    if kinds is not None:
        # Score other categories only. Do not refit or condition on outcomes.
        use[np.arange(len(use))[:, None], kinds] = False

    def squared(x):
        return ((x*use)**2).sum(axis=1)

    zero, base, full = [squared(target-hat) for hat in (0, ref, extended)]
    return dict(n=int(keep.sum()), zero=float(zero[keep].mean()), kind=float(base[keep].mean()),
                extended=float(full[keep].mean()), gain=pair.estimate(base-full, keep))


def choices(pair, wins, active, scores):
    require(wins.shape == (len(active), 2) and np.isin(wins, (0, 1)).all()
            and (wins[~active, 0] == wins[~active, 1]).all(), 'Changed absent roots')
    result, picked = {}, {}
    all_games = np.ones(len(wins), dtype=bool)
    for name, gap in scores.items():
        require(gap.shape == active.shape and np.isfinite(gap).all(), 'Invalid winner contrast')
        use = active & (gap < 0)
        outcome = picked[name] = np.where(use, wins[:, 1], wins[:, 0])
        delta = outcome - wins[:, 0]
        result[name] = dict(wins=int(outcome.sum()), switches=int(use.sum()),
                            gained=int((delta > 0).sum()), lost=int((delta < 0).sum()),
                            vs_favorite=pair.estimate(100.*delta, all_games))
    return dict(n=len(wins), favorite=int(wins[:, 0].sum()), alternative=int(wins[:, 1].sum()),
                heads=result, plan_minus={name: pair.estimate(100.*(picked['plan']-v), all_games)
                                          for name, v in picked.items() if name != 'plan'})


def evaluate(index, slot, wins, active, features, kinds, counts, reached):
    n = len(index)
    require(n == 1720 and active.dtype == reached.dtype == bool and active.shape == (n,)
            and features.shape == (n, 192) and counts.shape == (n, 2, 2, 128)
            and reached.shape == kinds.shape == (n, 2) and (counts >= 0).all()
            and all(np.array_equal(index[slot == i], np.arange(430)) for i in range(4))
            and np.array_equal(counts[:, :, 1].sum(-1)>0, reached)
            and not counts[~active].any() and not kinds[~active].any()
            and not features[~active].any(), 'Wrong horizon cohort')
    test = index % 3 == 0
    train = ~test & active
    valid = active[test]
    require(train.sum() == 1118 and valid.sum() == 557, 'Wrong fit split')
    types = contrast(kinds, 128)
    y = counts[:, 0].astype(float) - counts[:, 1]
    z = wins[:, 0].astype(float) - wins[:, 1]
    first, both, scores = predict(features[train], types[train], y[train], z[train],
                                  features[test], types[test])
    pair = Paired(index[test], slot[test])
    error = {}
    for j, name in enumerate(('current', 'next')):
        args = y[test, j], first[:, j], both[:, j]
        error[name] = dict(all=losses(pair, valid, *args),
                           other=losses(pair, valid, *args, kinds=kinds[test]),
                           paired_next=losses(pair, valid & reached[test].all(1), *args))
    play = choices(pair, wins[test], valid, scores)
    require((play['favorite'], play['alternative'], play['heads']['terminal']['wins'],
             play['heads']['terminal']['switches']) == (271, 260, 272, 182),
            'Did not reproduce original terminal regression')
    return dict(fit=int(train.sum()), errors=error, play=play)


def report(folder, pins):
    import plan_actions as replay
    import opening_pairs_score as source

    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and len(set(pins)) == len(pins) == 4,
            'Expected four CPU captures')
    rows, arrays = [], []
    for slot, pin in enumerate(pins):
        original = source.sample(folder, slot, replay.PINS[slot])
        data = replay.read(folder, slot, pin)
        require(np.array_equal(data['active'], [r[3] for r in original])
                and not data['before'].any(), 'Changed original intervention')
        rows.extend(original)
        arrays.append(data)
    index, slot, wins, active, _, _, features, _ = map(np.asarray, zip(*rows, strict=True))
    joint = [np.concatenate([a[name] for a in arrays]) for name in ('kinds', 'counts', 'reached')]
    return dict(pins=list(pins), **evaluate(index, slot, wins, active, features, *joint))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('pins', nargs=4)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
