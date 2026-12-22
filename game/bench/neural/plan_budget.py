"""E1267. Spend matched self-play samples on more openings or repeated continuations.

Called by plan_repeat_report after verification of all three draws.
Each allocation uses exactly the same training labels across its three fits.
No evaluation positions or post-action observations enter the predictors.
"""
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import opening_pairs_score as original
from plan_actions_score import Paired


def targets(roots, wins):
    """Signed Runner value to probability. Pad missing horizons with actual wins."""
    require(wins.shape == (len(roots), 2) and np.isin(wins, (0, 1)).all(), 'Invalid winners')
    result = np.zeros((len(roots), 3))
    for i, root in enumerate(roots):
        if root is None:
            require(wins[i, 0] == wins[i, 1], 'Unmatched unforked outcomes')
            continue
        values = np.repeat(wins[i, :, None].astype(float), 3, axis=1)
        require(len(root['future']) == 2, 'Missing future arm')
        for j, future in enumerate(root['future']):
            require(len(future) <= 2 and all(-1 <= v <= 1 for v in future), 'Bad value forecast')
            values[j, :len(future)] = (np.asarray(future)+1.)/2
        result[i] = values[0] - values[1]
    return result


def split(index):
    # Training indices 1..427 except multiples of three. Drop 428 to make
    # three equal groups before looking for a root. 429 remains held.
    groups = np.random.default_rng(1267).permutation(
        [i for i in range(428) if i % 3]).reshape(3, 95)
    use = np.array([np.isin(index, ids) for ids in groups])
    require(np.array_equal(use.sum(0), (index % 3 != 0) & (index < 428))
            and np.all(use.sum(1) == 380), 'Wrong budget groups')
    return use


def forecasts(features, labels, active, held, groups):
    """Fit separate heads. Average their play results, never their decisions."""
    require(groups.shape == (3, len(features)) and groups.dtype == bool
            and groups.sum(0).max() == 1 and not groups[:, held].any()
            and labels.shape == (3, len(features), 3) and np.isfinite(labels).all(),
            'Invalid training allocation')
    fit = active & groups.any(0)
    query = features[held]
    broad, deep = [], []
    for i, group in enumerate(groups):
        sub = group & active
        require(sub.any(), 'No eligible training pairs')
        broad.append(original.fit(features[fit], labels[i, fit], query))
        deep.append(original.fit(features[sub], labels[:, sub].mean(0), query))
    combined = original.fit(features[fit], labels[:, fit].mean(0), query)
    require(np.allclose(combined, np.mean(broad, axis=0), rtol=1e-10, atol=1e-12),
            'Repeated ridge fit changed')
    return dict(broad=np.stack(broad), deep=np.stack(deep), combined=combined[None])


def summarize(index, slot, active, features, labels, wins):
    held = index % 3 == 0
    groups = split(index)
    fit = active & groups.any(0)
    require(np.array_equal(index, np.tile(np.arange(430), 4))
            and np.array_equal(slot, np.repeat(np.arange(4), 430))
            and features.shape == (1720, 192) and np.isfinite(features).all()
            and active.dtype == bool and active.shape == (1720,)
            and wins.shape == (3, 1720, 2) and np.isin(wins, (0, 1)).all()
            and labels.shape == (3, 1720, 3) and not labels[:, ~active].any()
            and np.array_equal(labels[..., -1], wins[..., 0].astype(float)-wins[..., 1]),
            'Incorrect repeated values or split')
    models = forecasts(features, labels, active, held, groups)
    pair = Paired(index[held], slot[held])
    eligible = active[held]
    all_games = np.ones_like(eligible)
    a, b = wins[1:, held].astype(float).transpose(2, 0, 1)
    results, gain, error = {}, {}, {}

    def pp(effect):
        return pair.estimate(100*effect, all_games)

    for allocation, predictions in models.items():
        results[allocation] = {}
        for j, name in enumerate(original.NAMES):
            scores = predictions[:, :, j]
            pick = eligible & (scores < 0)
            # Average play across the three equally likely fitted selectors
            # and both new test draws, preserving whole registrations.
            delta = pick[:, None, :]*(b-a)
            change = gain[allocation, name] = delta.mean((0, 1))
            loss = error[allocation, name] = ((scores[:, None, :]-(a-b))**2).mean((0, 1))
            results[allocation][name] = dict(
                switches=pick.sum(1).tolist(), net=delta.sum((1, 2)).astype(int).tolist(),
                vs_favorite=pp(change), loss=pair.estimate(loss, eligible))

    def compare(left, right):
        return dict(win_points=pp(gain[left]-gain[right]),
                    error_reduction=pair.estimate(error[right]-error[left], eligible))

    effects = {name: dict(deep_minus_broad=compare(('deep', name), ('broad', name)),
                          combined_minus_broad=compare(('combined', name), ('broad', name)))
               for name in original.NAMES}
    horizon = {mode: compare((mode, 'two'), (mode, 'one')) for mode in models}
    return dict(scheduled_per_fit=int(groups.sum()), broad=int(fit.sum()),
                deep=(3*(groups & active).sum(1)).tolist(), evaluated=a.size, favorite=int(a.sum()),
                selectors=results, allocation=effects, two_minus_one=horizon)
