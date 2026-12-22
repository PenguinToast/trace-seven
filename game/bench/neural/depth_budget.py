"""E1409. Spend four nominal paired rounds on depth, breadth, or both.

Run depth_budget.py from operator game/ with one BLAS thread and CUDA
hidden. Reuse E1326's fixed private worlds for offline diagnostics only.
Early terminals and skipped turns mean actual compute need not match.
"""
from itertools import combinations
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from plan_actions_score import Paired


def allocations(deep):
    """Partition the five draws into scored, extended, shallow and unused."""
    require(type(deep) is int and deep in (0, 1, 2), 'Wrong horizon budget')
    for score in range(5):
        pool = [i for i in range(5) if i != score]
        for long in combinations(pool, deep):
            other = [i for i in pool if i not in long]
            for short in combinations(other, 4-2*deep):
                yield score, long, short


def design(gap, deep):
    """A minus B. Only the scoring draw contributes the terminal label."""
    require(gap.ndim == 3 and gap.shape[0] == 5 and gap.shape[2] == 3
            and np.isfinite(gap).all() and np.abs(gap).max() <= 1
            and np.isin(gap[..., 2], [-1, 0, 1]).all(), 'Invalid forecast panel')
    rows, labels = [], []
    for score, long, short in allocations(deep):
        columns = [gap[sorted(long+short), :, 0].mean(0)]
        if long:
            paths = gap[list(long)]
            columns.append((paths[:, :, 1]-paths[:, :, 0]).mean(0))
        rows.append(np.stack(columns, axis=-1))
        labels.append(gap[score, :, 2])
    return np.stack(rows), np.stack(labels)


def fit(x, y, train):
    """One shared antisymmetric calibration per allocation, no intercept."""
    require(x.shape[:-1] == y.shape and x.ndim == 3 and train.shape == y.shape[1:]
            and train.dtype == bool and train.any(), 'Mismatched calibration rows')
    coef, _, rank, _ = np.linalg.lstsq(x[:, train].reshape(-1, x.shape[-1]),
                                      y[:, train].ravel(), rcond=None)
    require(rank == len(coef) and np.isfinite(coef).all(), 'Unidentified depth coefficients')
    return coef


def score(prediction, truth):
    """A wins a tie. Average assignment and suffix uncertainty within root."""
    require(prediction.ndim == 2 and prediction.shape == truth.shape and np.isfinite(prediction).all(),
            'Mismatched predictions')
    pick = prediction < 0
    gain = -(pick*truth).mean(0)
    # Positive is better than forecasting zero. This paired difference
    # cancels the square of the noisy independent terminal observation.
    reduction = (2*prediction*truth-prediction**2).mean(0)
    return pick, gain, reduction


def compare(index, slot, active, gap):
    require(np.array_equal(index, np.tile(np.arange(430), 4))
            and np.array_equal(slot, np.repeat(np.arange(4), 430)), 'Changed learner or registration order')
    held = index % 3 == 0
    pair = Paired(index[held], slot[held])
    all_games = np.ones(int(held.sum()), dtype=bool)
    require(active.dtype == bool and active.shape == index.shape == gap.shape[1:2]
            and not gap[:, ~active].any(), 'Nonidentical absent forks')
    train = ~held & active

    def summary(win, error):
        return dict(points=pair.estimate(100*win, all_games), mse_reduction=pair.estimate(error, all_games))

    result = {}
    for name, deep in (('breadth', 0), ('mixed', 1), ('depth', 2)):
        x, y = design(gap, deep)
        coef = fit(x, y, train)
        pred = x[:, held] @ coef
        switch, gain, reduction = score(pred, y[:, held])
        row = dict(assignments=len(y), coefficients=coef.tolist(), switch_rate=float(switch.mean()),
                   versus_favorite=summary(gain, reduction))
        if deep == 0:
            broad_gain, broad_reduction = gain, reduction
        else:
            # Keep exactly the first-round paths in this allocation. Refit
            # the first coefficient to isolate information from the extension.
            control = fit(x[..., :1], y, train)
            pick, base_gain, base_reduction = score(x[:, held, :1] @ control, y[:, held])
            row.update(first_only_coefficient=float(control[0]), changed=float((pick != switch).mean()),
                       versus_first_only=summary(gain-base_gain, reduction-base_reduction),
                       versus_breadth=summary(gain-broad_gain, reduction-broad_reduction))
        result[name] = row
    return dict(train=int(train.sum()), scheduled=int(held.sum()), eligible=int(active[held].sum()),
                **result)


def read(folder):
    import draw_adjustment
    import fork_race_results as paired
    from native_audit import POLICY_LIMIT

    # The pinned source reader verifies work, intervention, common prefix,
    # ordered action tapes and the independent audit on both arms.
    all_scores, masks, steps, horizons = [], [], [], []
    for slot in range(4):
        draws = []
        for _, _, roots, arms, data in paired.sources(folder, slot, draw_adjustment.PINS[slot::4]):
            active = np.asarray([bool(root) for root in roots])
            require(np.array_equal(active, data['active']), 'Changed opening mask')
            if not draws:
                masks.append(active)
            require(np.array_equal(masks[-1], active), 'Changed opening across draws')
            steps.extend(end['steps'] for arm in arms for end in arm['ends'])
            horizons.extend(len(f) for root in roots if root for f in root['future'])
            wins = paired.delayed_state.outcomes(arms)
            draws.append(paired.values(roots, wins))
        all_scores.append(np.stack(draws))
    scores = np.concatenate(all_scores, axis=1)
    active = np.concatenate(masks)
    require(scores.shape == (5, 1720, 2, 3) and active.sum() == 1675 and len(steps) == 17200
            and len(horizons) == 2*5*active.sum() and 0 < min(steps) <= max(steps) < POLICY_LIMIT,
            'Incomplete or capped E1326 data')
    coverage = dict(games=len(steps), max_steps=max(steps), step_cap=POLICY_LIMIT, caps=0,
                    live_forecast_counts=np.bincount(horizons, minlength=3).tolist(),
                    active=int(active.sum()))
    return active, scores, coverage


def study(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU only')
    active, scores, coverage = read(folder)
    index = np.tile(np.arange(430), 4)
    slot = np.repeat(np.arange(4), 430)
    held = index % 3 == 0
    coverage['held_wins'] = scores[:, held, :, 2].sum((0, 1)).astype(int).tolist()
    result = compare(index, slot, active, scores[:, :, 0]-scores[:, :, 1])
    require(result['train'] == 1118 and result['eligible'] == 557, 'Different E1267 split')
    return dict(coverage=coverage, **result)


if __name__ == '__main__':
    print(json.dumps(study(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
