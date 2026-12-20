"""E610. One damped natural policy step on each E475 final readout.

From game/ run step_fit.py DIR ARM using one BLAS thread. Only training
histories enter the fit. Whole-game KL here means summed conditional menu
KL on logged paths, not KL on fresh paths from the changed policy.
"""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import opening_tapes
from queue_streams import WINDOWS
from span_parents import PARENTS


BUDGET = .12
TEMPERATURES = (1., .6)
FOLDS = 5
WIDTH = 192
METHODS = ('terminal', 'gae')


def partition(pairs):
    """Neither aliases nor repetitions in the other lane should cross a split."""
    keys = [json.dumps([(d['identity'], d['cards']) for d in pair], sort_keys=True) for pair in pairs]
    unique = sorted(set(keys), key=lambda x: sha256(('step-610/'+x).encode()).digest())
    ids = {key: i for i, key in enumerate(unique)}
    return np.array([ids[key] for key in keys])


def starts(count):
    return np.cumsum(count, dtype=np.int64)-count


def logprob(logits, offset, count):
    """Ragged per-menu softmax. No padding contributes to the Fisher matrix."""
    x = logits - np.repeat(np.maximum.reduceat(logits, offset), count)
    return x - np.repeat(np.log(np.add.reduceat(np.exp(x), offset)), count)


def centered(x, logits, count):
    offset = starts(count)
    prob = np.exp(logprob(logits, offset, count))
    avg = np.add.reduceat(x*prob[:, None], offset, axis=0)
    return x - np.repeat(avg, count, axis=0), prob


def credit(game, z, value):
    """Both terminal and .8 GAE credit in one seat's voluntary chronology."""
    ordered = game.argsort(kind='stable')
    next_value = np.empty(len(game), dtype=float)
    future, last = 0., -1
    for i in ordered[::-1]:
        if game[i] != last:
            last, future = game[i], z[i]
        next_value[i] = future
        future = value[i] + .8*(future-value[i])
    return np.column_stack((z-value, next_value-value))


def direction(fisher, score):
    """Use one mean eigenvalue of damping, fixed before panel measurement."""
    damp = np.trace(fisher) / len(fisher)
    require(np.isfinite(damp) and damp > 0, 'Degenerate training features')
    return np.linalg.solve(fisher + damp*np.eye(len(fisher)), score)


def measure(logits, offset, count, temperature):
    logp = logprob(logits/temperature, offset, count)
    p = np.exp(logp)

    def kl(change):
        logq = logprob(logp + change/temperature, offset, count)
        return np.add.reduceat(p*(logp-logq), offset)
    return kl


def calibrate(logits, change, count, game, games, budget=BUDGET):
    """Monotone scalar search. Require the bound at both temperatures independently."""
    require(len(change) == len(logits) == int(count.sum()) and 0 < budget < 1
            and len(game) == len(count) and game.min() >= 0 and game.max() < games
            and (count > 1).all(), 'Invalid KL input')
    offset = starts(count)
    tests = [measure(logits, offset, count, t) for t in TEMPERATURES]
    def cost(scale):
        return [fn(scale*change).sum()/games for fn in tests]
    lo, hi = 0., 1.
    while max(cost(hi)) < budget:
        hi *= 2
        require(hi < 1e6, 'No measurable change')
    for _ in range(24):
        mid = (lo+hi)/2
        if max(cost(mid)) <= budget:
            lo = mid
        else:
            hi = mid
    require(lo > 0 and np.isfinite(lo), 'Invalid policy scale')
    stats = {}
    for t, fn in zip(TEMPERATURES, tests, strict=True):
        values = fn(lo*change)
        totals = np.bincount(game, values, minlength=games)
        require(np.isfinite(values).all() and min(values) >= -1e-10 and totals.mean() <= budget+1e-10,
                'Invalid conditional KL')
        stats[str(t)] = dict(mean=float(totals.mean()), p95=float(np.quantile(totals, .95)),
                             max=float(totals.max()), per_move=float(values.mean()))
    return lo, stats


def data(path, arm, lane):
    origin, ids = opening_tapes.load(arm, lane)
    pairs = json.loads(origin.read_bytes())['pairs']
    choices = json.loads(origin.with_suffix('.choices.json').read_bytes())
    checked = json.loads(origin.with_suffix('.audit.json').read_bytes())['checked']
    with path.open('rb') as f:
        pin = file_digest(f, 'sha256').hexdigest()
        f.seek(0)
        with np.load(f, allow_pickle=False) as t:
            require(all(t[k].item() == v for k, v in dict(
                arm=arm, lane=lane, parent=PARENTS['span-'+arm]['checkpoint'],
                marker=opening_tapes.MARKERS[arm, lane], simulator=WINDOWS,
                steps=sum(v['steps'] for v in checked), observations=sum(len(choices[i]) for i in ids)).items()),
                'Changed capture provenance')
            rows, values = t['rows'], t['values']
            x, logits = t['features'], t['logits']
    game, seat, count, pick, z = rows.T
    wins = np.array([1 if a['winner']=='corp' else -1 for a in checked])
    require(ids == tuple(range(430)) and 0 <= game.min() and game.max() < 430
            and np.isin(seat, [0, 1]).all() and np.array_equal(z, wins[game]*(1-2*seat))
            and (count > 1).all() and ((pick >= 0) & (pick < count)).all()
            and x.shape == (count.sum(), WIDTH) and logits.shape == (len(x),)
            and values.shape == (len(game),) and (np.abs(values) <= 1.).all()
            and np.isfinite(logits).all() and np.isfinite(x).all(), 'Invalid training rows')
    # Fixed-action replay verified every row. Recheck the nonzero choices
    # here because removing a forced response can only remove a zero.
    observed = [[] for _ in ids]
    for i, a in zip(game, pick, strict=True):
        if a:
            observed[i].append(a)
    require(all(observed[i] == [k for k in choices[i] if k] for i in ids), 'Mismatched action records')
    return x, logits, rows, values, partition(pairs[:430]), pin

def fit_seat(tables, side, ids):
    # Keep per-fold sufficient statistics so a prediction never uses
    # its own matchup's labels or information matrix.
    fisher = np.zeros((FOLDS, WIDTH, WIDTH))
    scores = np.zeros((FOLDS, WIDTH, 2))
    gradients, pieces, outcomes, game_ids, counts, raw_logits = [], [], [], [], [], []
    for lane, (features, logits, rows, values, _, _) in enumerate(tables):
        take = rows[:, 1] == side
        game, _, count, picked, z = rows[take].T
        # Concatenation offsets are for the full file, including the other seat.
        offsets = starts(rows[:, 2])[take]
        response = credit(game, z, values[take].astype(float))
        game_ids.append(game+len(ids)*lane)
        counts.append(count)
        outcomes.append(response)
        for head in range(0, len(count), 2048):
            sl = slice(head, head+2048)
            width = count[sl]
            idx = np.repeat(offsets[sl]-starts(width), width)+np.arange(width.sum())
            likelihood = logits[idx].astype(float)
            x, prob = centered(features[idx].astype(float), likelihood, width)
            choice = x[starts(width)+picked[sl]]
            fold = ids[game[sl]] % FOLDS
            bucket = np.repeat(fold, width)
            weighted = x*np.sqrt(prob[:, None])
            for k in range(FOLDS):
                xf = weighted[bucket == k]
                fisher[k] += xf.T @ xf
                scores[k] += choice[fold == k].T @ response[sl][fold == k]
            gradients.append(choice)
            raw_logits.append(likelihood)
            # Keep the original FP32 post-GELU inputs for exact logit shifts.
            pieces.append(features[idx])

    scale_by_game = 2*len(ids)
    game = np.concatenate(game_ids)
    count = np.concatenate(counts)
    grad = np.concatenate(gradients)
    response = np.concatenate(outcomes)
    fold = ids[game % len(ids)] % FOLDS
    total = fisher.sum(0)
    g = scores.sum(0)
    weight = direction(total, g)
    # Compare terminal credit with the usual .8 trace on identical menus.
    # The same Fisher and trust budget apply to both, separately per seat.
    change = np.concatenate([x @ weight for x in pieces])
    logits = np.concatenate(raw_logits)
    offset = starts(count)
    direction_checks = []
    # Standardize each held-out inner product using only the training
    # fold's quadratic KL at temperature 1. No use of held-out outcomes
    # in scaling. A unit is one game, including zero-choice games.
    for k in range(FOLDS):
        train = ids % FOLDS != k
        test = fold == k
        learn = np.arange(FOLDS) != k
        matrix = fisher[learn].sum(0)
        update = direction(matrix, scores[learn].sum(0))
        norm = np.sqrt((update*(matrix @ update)).sum(0)/(4*train.sum()))
        require((norm > 0).all(), 'Degenerate split')
        prediction = grad[test] @ (update*(np.sqrt(BUDGET)/norm))
        directional = 50 * prediction.T @ response[test] / (2*(~train).sum())
        direction_checks.append(dict(pairs=int((~train).sum()), observations=int(test.sum()),
                                     points=directional.tolist()))
    cross = np.average([s['points'] for s in direction_checks], axis=0,
                       weights=[s['pairs'] for s in direction_checks])
    result = {}
    best = logits == np.repeat(np.maximum.reduceat(logits, offset), count)
    for j, name in enumerate(METHODS):
        scale, budget = calibrate(logits, change[:, j], count, game, scale_by_game)
        delta = weight[:, j]*scale
        new_logits = logits+change[:, j]*scale
        flips = np.maximum.reduceat(new_logits, offset) > np.maximum.reduceat(
            np.where(best, new_logits, -np.inf), offset)
        result[name] = delta, dict(games=scale_by_game, voluntary=len(game), options=len(logits),
                                   rank_changes=int(flips.sum()), scale=scale, norm=float(np.linalg.norm(delta)),
                                   kl=budget, cross_folds=direction_checks, held_out=cross.tolist(),
                                   fitted_points=(50*delta @ g/scale_by_game).tolist())
    return result


def fit(folder, arm):
    tapes = [data(folder/f'{arm}{i}.npz', arm, i) for i in (0, 1)]
    ids = tapes[0][4]
    require(np.array_equal(ids, tapes[1][4]) and len(np.unique(ids)) == 429, 'Changed registration split')
    pins = [t[-1] for t in tapes]
    seats = {name: fit_seat(tapes, i, ids) for i, name in enumerate(('corp', 'runner'))}
    for method, stem in zip(METHODS, ('fit', 'gae'), strict=True):
        delta = np.stack([entry[method][0] for entry in seats.values()])
        metrics = {name: entry[method][1] for name, entry in seats.items()}
        notes = dict(arm=arm, budget=BUDGET, temperatures=TEMPERATURES, groups=len(np.unique(ids)),
                     parent=PARENTS['span-'+arm]['checkpoint'], capture_sha256=pins, seats=metrics,
                     columns=METHODS, rows=METHODS, method=method)
        out = folder/f'{stem}-{arm}.npz'
        with out.open('xb') as f:
            np.savez(f, delta=delta, budget=BUDGET, arm=arm, parent=notes['parent'], method=method,
                     report=json.dumps(notes, sort_keys=True, allow_nan=False))
        print(method, out, sha256(out.read_bytes()).hexdigest())


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('arm', choices=['a', 'b'])
    args = p.parse_args()
    fit(args.folder, args.arm)
