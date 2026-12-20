"""E628. Reduce noise in .8 GAE with an action-dependent control variate.

Evaluate the final policy weight gradient at the behavior parameters. For a
score vector x = d log pi(a), subtract alpha times the zero-mean quantity
x q(a) - sum_b pi(b) x_b q(b). Both the menu predictor and the coefficient
are estimated on other registrations. The identity assumes exact on-policy
draws. Here the FP32 replica approximates the archived BF16 behavior.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from future_credit import coefficient
from step_fit import FOLDS, PARENTS, WIDTH, centered, credit, data, direction, starts


def games(tape, seat):
    """Gather a seat's voluntary menus, preserving their original chronology."""
    features, logits, rows, values, _, _ = tape
    take = np.flatnonzero(rows[:, 1] == seat)
    take = take[rows[take, 0].argsort(kind='stable')]
    game, _, count, pick, z = rows[take].T
    gae = credit(game, z, values[take].astype(float))[:, 1]
    offsets = starts(rows[:, 2])[take]
    for index, i, n in zip(*np.unique(game, return_index=True, return_counts=True), strict=True):
        block = slice(i, i+n)
        width = count[block]
        pos = np.repeat(offsets[block]-starts(width), width)+np.arange(width.sum())
        x, p = centered(features[pos].astype(float), logits[pos].astype(float), width)
        yield index, gae[block], x[starts(width)+pick[block]], x, p


def fit(grams, products):
    """Test fold k. Calibrate on k+1. Fit on the remaining three folds."""
    slopes = []
    for k in range(FOLDS):
        train = ~np.isin(np.arange(FOLDS), [k, (k+1) % FOLDS])
        slopes.append(direction(grams[train].sum(0), products[train].sum(0)))
    return np.array(slopes)


def control(choice, x, p):
    """For q = x @ w, multiplying this matrix by w gives the game correction."""
    return choice.T @ choice - x.T @ (x*p[:, None])


def calibrate(folds, observed, test, calibration):
    corrected = np.empty_like(observed)
    alpha = np.empty(FOLDS)
    for k in range(FOLDS):
        cal = folds == (k+1) % FOLDS
        take = folds == k
        require(cal.any() and take.any(), 'Missing held-out fold')
        alpha[k] = coefficient(observed[cal], calibration[cal, None])[0]
        corrected[take] = observed[take]-alpha[k]*test[take]
    return corrected, alpha


def summarize(ids, observed, corrected):
    """Resample complete registration groups with both game streams together."""
    n = len(ids)
    groups = len(np.unique(ids))
    require(np.array_equal(np.unique(ids), np.arange(groups)) and len(observed) == 2*n
            and observed.shape == corrected.shape, 'Unpaired game streams')
    totals = np.zeros((groups, 2))
    streams = np.stack((observed, corrected), axis=1)
    np.add.at(totals, np.tile(ids, 2), np.einsum('ijk,ijk->ij', streams, streams))
    draws = np.random.default_rng(628).multinomial(groups, np.full(groups, 1/groups), size=4000)
    samples = draws @ totals
    paired = samples[:, 1]/samples[:, 0]
    # Form each cosine from two lanes evaluated under the same held-out fit.
    # Combining vectors across folds would mix fit and test registrations.
    per_fold = []
    for k in range(FOLDS):
        take = ids % FOLDS == k
        left, right = [lane[take].sum(0) for lane in np.split(streams, 2)]
        norm = np.linalg.norm(left, axis=1)*np.linalg.norm(right, axis=1)
        require(min(norm) > 0, 'No fold gradient')
        per_fold.append(np.einsum('ij,ij->i', left, right)/norm)
    base, changed = totals.sum(0)
    return dict(games=2*n, groups=groups, ratio=float(changed/base),
                paired95=np.quantile(paired, [.025, .975]).tolist(),
                cosine_columns=['gae', 'corrected'], cosine_by_fold=np.array(per_fold).tolist(),
                mean_cosine=np.mean(per_fold, axis=0).tolist())


def evaluate(tapes, seat):
    ids = tapes[0][4]
    require(len(tapes) == 2 and np.array_equal(ids, tapes[1][4]), 'Mismatched schedules')
    n = len(ids)
    folds = np.tile(ids % FOLDS, 2)
    observations = 0
    grams = np.zeros((FOLDS, WIDTH, WIDTH))
    observed = np.zeros((2*n, WIDTH))
    delta = np.zeros((2*n, WIDTH, WIDTH))
    for lane, tape in enumerate(tapes):
        for game, target, choice, x, p in games(tape, seat):
            g = game+n*lane
            observed[g] = choice.T @ target
            delta[g] = control(choice, x, p)
            observations += len(target)
            grams[folds[g]] += choice.T @ choice
    # Regress either per-action GAE on sampled scores or the game gradient
    # directly on the game correction matrix. The same ridge rule applies.
    action_rhs = np.zeros((FOLDS, WIDTH))
    game_rhs = np.zeros_like(action_rhs)
    game_grams = np.zeros_like(grams)
    for k in range(FOLDS):
        d = delta[folds == k].reshape(-1, WIDTH)
        y = observed[folds == k]
        action_rhs[k] = y.sum(0)
        game_grams[k] = d.T @ d
        game_rhs[k] = d.T @ y.ravel()
    results = dict(choices=observations)
    for key, slopes in [('action', fit(grams, action_rhs)), ('game', fit(game_grams, game_rhs))]:
        test = np.einsum('nij,nj->ni', delta, slopes[folds])
        # A row in fold j calibrates only the fit whose test fold is j-1.
        calibration = np.einsum('nij,nj->ni', delta, slopes[(folds-1) % FOLDS])
        corrected, alpha = calibrate(folds, observed, test, calibration)
        results[key] = dict(alpha=alpha.tolist(), **summarize(ids, observed, corrected))
    return results


def run(folder, arm, reference):
    tapes = [data(folder/f'{arm}{i}.npz', arm, i) for i in (0, 1)]
    pins = [t[-1] for t in tapes]
    with np.load(reference/f'gae-{arm}.npz', allow_pickle=False) as f:
        notes = json.loads(f['report'].item())
    require(notes['capture_sha256'] == pins and notes['arm'] == arm and notes['method'] == 'gae'
            and notes['parent'] == PARENTS['span-'+arm]['checkpoint']
            and len(np.unique(tapes[0][4])) == notes['groups'] == 429, 'Wrong E610 captures')
    return dict(captures=pins, parent=notes['parent'],
                seats={name: evaluate(tapes, i) for i, name in enumerate(('corp', 'runner'))})


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('out', type=Path)
    p.add_argument('--reference', type=Path, default=Path('.neural/step-e610'))
    args = p.parse_args()
    result = {arm: run(args.folder, arm, args.reference) for arm in 'ab'}
    raw = json.dumps(result, indent=2, allow_nan=False).encode()
    with args.out.open('xb') as f:
        f.write(raw)
    print(sha256(raw).hexdigest(), raw.decode())
