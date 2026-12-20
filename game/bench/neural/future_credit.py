"""E612. Can subtracting later policy randomness help terminal credit?

Use the E610 opening captures. This tests gradient second moments, without
a new rollout, a learner update, or access to any development results.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from step_fit import FOLDS, WIDTH, METHODS, centered, credit, data, direction, starts


def future(game, seat, innovations):
    """Sum strictly later signed innovations from either player on the same deal."""
    require(len(game) == len(seat) == len(innovations) and np.isin(seat, [0, 1]).all()
            and np.min(game) >= 0, 'Invalid future history')
    result = np.empty_like(innovations)
    running = np.zeros((int(game.max())+1, innovations.shape[1]))
    signs = 1-2*seat.astype(float)
    for i in range(len(game)-1, -1, -1):
        g = game[i]
        result[i] = signs[i]*running[g]
        running[g] += signs[i]*innovations[i]
    return result


def score_rows(table):
    features, logits, rows, values, ids, _ = table
    game, seat, count, picked, z = rows.T
    n = len(game)
    score = np.empty((n, WIDTH))
    offset = starts(count)
    targets = np.empty((n, 2))
    for s in (0, 1):
        loc = seat == s
        targets[loc] = credit(game[loc], z[loc], values[loc].astype(float))
    for i in range(0, n, 2048):
        j = min(n, i+2048)
        section = slice(offset[i], offset[j] if j < n else len(logits))
        x, _ = centered(features[section].astype(float), logits[section].astype(float), count[i:j])
        score[i:j] = x[offset[i:j]-offset[i]+picked[i:j]]
    return game, seat, score, targets, ids


def accumulate(game, score, credit, n):
    """One last-layer update vector per game and credit method."""
    out = np.zeros((n, credit.shape[1], score.shape[1]))
    for k in range(credit.shape[1]):
        np.add.at(out[:, k], game, credit[:, k, None]*score)
    return out


def coefficient(y, c):
    """Each future correction gets a separate scalar from calibration games."""
    denom = np.einsum('ijk,ijk->j', c, c)
    return np.divide(np.einsum('ik,ijk->j', y, c), denom, out=np.zeros_like(denom), where=denom > 0)


def fold_step(scores, labels, game, seat, train):
    # A regression of advantage on the sampled score. Only the fitted slopes
    # are needed, with no intercept so the prediction stays policy centered.
    active = train[game]
    result = np.zeros_like(labels)
    for side in (0, 1):
        take = active & (seat == side)
        x = scores[take]
        coef = direction(x.T @ x, x.T @ labels[take])
        out = ~active & (seat == side)
        result[out] = scores[out] @ coef
    return result


def evaluate(lanes):
    """Three folds fit the slope, one calibrates, one evaluates. Rotate five ways."""
    require(len(lanes) == 2 and np.array_equal(lanes[0][-1], lanes[1][-1]), 'Unpaired lanes')
    ids = lanes[0][-1]
    game = np.concatenate([a[0]+i*len(ids) for i, a in enumerate(lanes)])
    seat, scores, labels = (np.concatenate([lane[i] for lane in lanes]) for i in (1, 2, 3))
    folds = np.tile(ids % FOLDS, 2)
    n = len(folds)
    squared = np.full((n, 2, 4), np.nan)
    factors = np.empty((FOLDS, 2, 2))
    for k in range(FOLDS):
        test = folds == k
        cal = folds == (k+1) % FOLDS
        train = ~(cal | test)
        active = ~train[game]
        innovation = fold_step(scores, labels, game, seat, train)
        deferred = future(game[active], seat[active], innovation[active])
        for s in (0, 1):
            rows = active & (seat == s)
            observed = accumulate(game[rows], scores[rows], labels[rows], n)
            changes = accumulate(game[rows], scores[rows], deferred[seat[active] == s], n)
            factor = coefficient(observed[cal, 0], changes[cal])
            factors[k, s] = factor
            corrected = observed[test, :1] - factor[None, :, None]*changes[test]
            all_estimates = np.concatenate([observed[test], corrected], axis=1)
            squared[test, s] = np.einsum('ijk,ijk->ij', all_estimates, all_estimates)
    require(np.isfinite(squared).all(), 'Missing held-out scores')
    return squared, factors


def summarize(squared, factors, ids):
    """Group all games for the same matchup, conditioning on the fitted folds."""
    require(squared.shape == (2*len(ids), 2, 4), 'Incomplete second moments')
    rng = np.random.default_rng(612)
    groups = len(np.unique(ids))
    totals = np.zeros((groups, 2, 4))
    np.add.at(totals, np.tile(ids, 2), squared)
    draws = rng.multinomial(groups, np.full(groups, 1/groups), size=4000)
    rows = {}
    for s, name in enumerate(('corp', 'runner')):
        sums = totals[:, s].sum(0)
        samples = draws @ totals[:, s]
        report = {}
        for i, method in enumerate(('ordinary_gae', 'future_terminal', 'future_gae'), start=1):
            relative = samples[:, i]/samples[:, 0]
            report[method] = dict(ratio=float(sums[i]/sums[0]),
                                  paired95=np.quantile(relative, [.025, .975]).tolist())
            if i >= 2:
                report[method]['calibration'] = factors[:, s, i-2].tolist()
        rows[name] = report
    return rows


def run(folder, arm):
    tapes = [data(folder/f'{arm}{i}.npz', arm, i) for i in (0, 1)]
    pins = [t[-1] for t in tapes]
    for method, prefix in zip(METHODS, ('fit', 'gae'), strict=True):
        with np.load(folder/f'{prefix}-{arm}.npz', allow_pickle=False) as f:
            row = json.loads(f['report'].item())
            require(row['capture_sha256'] == pins and row['arm'] == arm and row['method'] == method,
                    'Different E610 inputs')
    lanes = [score_rows(t) for t in tapes]
    del tapes
    return dict(captures=pins, seats=summarize(*evaluate(lanes), lanes[0][-1]))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('out', type=Path)
    args = p.parse_args()
    result = {arm: run(args.folder, arm) for arm in 'ab'}
    with args.out.open('x') as f:
        json.dump(result, f, indent=2, allow_nan=False)
    print(json.dumps(result))
