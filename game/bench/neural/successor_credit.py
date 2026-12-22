"""E1436. Predict the next voluntary main and compose forecasts across turns.

Operator game/, E1429 CPU environment. The fit uses unbranched self-play.
Only scoring opens the five paired continuation tapes. No saved models.
"""
from collections import defaultdict
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import draw_adjustment
import menu_context_value as menu
import opening_value
from plan_actions import checked

N, WIDTH = 430, 192
BACKUPS = 24
RIDGE = .02
NAMES = ('immediate', 'direct1', 'direct2', 'model1', 'model2', 'shuffle2')


def inputs(folder):
    data, _, _, logged, residual = opening_value.dataset(folder)
    raw = checked(folder/menu.capture.FILE, menu.PIN)
    with np.load(BytesIO(raw), allow_pickle=False) as f:
        state = f['state'].astype(float)
    n = data['n']
    require(state.shape == (len(n), menu.STATE) and np.array_equal(state[:, 0], data['turn'])
            and np.array_equal(data['game'] % N, data['match']) and (np.diff(data['game']) >= 0).all()
            and ((logged >= 0) & (logged < n)).all(), 'Inconsistent menu order')
    data.update(state=np.arcsinh(state), logged=logged, terminal=residual.astype(float))
    return data


def edges(game, turn, residual):
    """Stop at the next played main, including across skipped rounds.

    Residual is the signed terminal outcome minus this menu's forecast.
    At the last menu the next residual is zero and no state survives.
    """
    require(game.ndim == 1 and len(game) and game.shape == turn.shape == residual.shape
            and np.isfinite(residual).all() and (np.diff(game) >= 0).all()
            and (turn >= 1).all() and ((np.diff(game) > 0) | (np.diff(turn) >= 0)).all(),
            'Invalid main sequence')
    i = np.arange(len(game))
    same = np.r_[game[1:] == game[:-1], False]
    delta = residual-np.where(same, np.roll(residual, -1), 0.)
    jump = np.where(same, np.roll(turn, -1)-turn, -1)
    first = np.maximum.accumulate(np.where(np.r_[True, jump[:-1] != 0], i, 0))
    ordinal = i-first
    direct = np.empty((len(i), 2))
    span = np.empty((len(i), 2), dtype=int)
    for a, b in zip(np.r_[0, i[~same][:-1]+1], i[~same]+1, strict=True):
        j = a + np.searchsorted(turn[a:b], turn[a:b, None]+[1, 2])
        direct[a:b] = residual[a:b, None]-np.where(j < b, residual[np.minimum(j, b-1)], 0.)
        span[a:b] = j-i[a:b, None]
    return delta, jump, ordinal, direct, span


def compose(immediate, same, advance, depth=BACKUPS):
    """Expect future action residuals to average to zero under the frozen actor.

    Matrices predict unnormalized next features times the respective event
    indicator. A jump of two or more consumes either horizon in one step.
    """
    k = same.shape[1]
    require(immediate.ndim == 1 and same.shape == advance.shape == (len(immediate), k)
            and 0 < k <= len(immediate) and type(depth) is int and depth > 0, 'Invalid backup')
    w = np.zeros((len(immediate), 2))
    for _ in range(depth):
        future = same @ w[:k]
        future[:, 1] += advance @ w[:k, 0]
        w = immediate[:, None]+future
    require(np.isfinite(w).all(), 'Unstable backup')
    return w


def shuffle_indices(turn, ordinal, jump, rng):
    """Preserve absolute turn, main ordinal and boundary type."""
    bins = defaultdict(list)
    for i in np.flatnonzero((jump == 0) | (jump == 1)):
        bins[turn[i], ordinal[i], jump[i]].append(i)
    perm = np.arange(len(turn))
    for bucket in bins.values():
        perm[bucket] = rng.permutation(bucket)
    return perm


def basis(context, action):
    x = context-context.mean(0)
    x /= np.maximum(.01, x.std(0))
    x = np.column_stack((np.ones(len(x)), x))
    # Never center on selected actions. Each action was already centered
    # under its own legal menu, so future actions integrate to zero.
    sd = np.maximum(.01, np.sqrt((action**2).mean(0)))
    design = np.column_stack((x, action/sd))
    gram = design.T@design
    gram.flat[::len(gram)+1] += RIDGE*len(x)
    gram[0, 0] = len(x)
    return x, sd, design, gram


def learn(context, action, game, turn, residual, seed):
    """One lane and training registrations only. Same basis for all fits."""
    delta, jump, ordinal, direct, span = edges(game, turn, residual)
    x, sd, design, gram = basis(context, action)
    perm = shuffle_indices(turn, ordinal, jump, np.random.default_rng(seed))

    # Predict expected features with an explicit survival column. The
    # absorbing reward has no successor. Only logs supply future labels.
    rhs = [design.T@np.column_stack((delta, direct))]
    for index in (np.arange(len(x)), perm):
        for k in (0, 1):
            active = jump == k
            rhs.append(design[active].T@x[index[active]+1])
    fit = np.linalg.solve(gram, np.column_stack(rhs))
    d = fit[:, 0]
    same, next_turn, shuffled, other = np.split(fit[:, 3:], 4, axis=1)
    model = compose(d, same, next_turn)
    null = compose(d, shuffled, other)
    coefficients = np.column_stack((fit[:, :3], model, null[:, 1]))
    longer = compose(d, same, next_turn, 2*BACKUPS)
    return coefficients[len(x[0]):]/sd[:, None], dict(
        rows=len(game), games=len(np.unique(game)), terminal=int((jump == -1).sum()),
        skipped=int((jump >= 2).sum()), permuted=int(np.sum(perm != np.arange(len(x)))),
        beyond_cap=int((span[:, 1] > BACKUPS).sum()),
        tail=float(np.linalg.norm(longer-model)/max(1e-12, np.linalg.norm(longer))))


def training(data, slot, held):
    """Select only fitting registrations and accumulate the policy covariance."""
    rows = (data['game']//N == slot) & (data['match']%3 != held)
    idx = np.flatnonzero(rows)
    require(held in range(3) and slot in range(4) and len(idx) > 0, 'Missing split')
    offsets = np.r_[0, data['n'].cumsum()]
    # Bound memory by reducing fitting menus in chunks.
    context, action = [], []
    cov = np.zeros((WIDTH, WIDTH))
    for group in np.array_split(idx, max(1, len(idx)//1024)):
        n = data['n'][group]
        start = np.r_[0, n.cumsum()[:-1]]
        items = np.arange(n.sum())+np.repeat(offsets[group]-start, n)
        p = data['p'][items].astype(float)
        z = data['z'][items].astype(float)
        require((np.add.reduceat(p, start) == 1.).all(), 'Incomplete probability mass')
        mean = np.add.reduceat(p[:, None]*z, start, axis=0)
        z -= np.repeat(mean, n, axis=0)
        action.append(z[start+data['logged'][group]])
        context.append(np.column_stack((mean, data['state'][group])))
        cov += z.T@(z*p[:, None])
    return idx, np.vstack(context), np.vstack(action), cov


def fit(data, slot, held):
    """Return action-layer directions at equal RMS on fitting menus."""
    idx, context, action, cov = training(data, slot, held)
    moves, info = learn(context, action, data['game'][idx], data['turn'][idx],
                        data['terminal'][idx], [1436, slot, held])
    scale = np.sqrt((moves*(cov@moves)).sum(0)/len(idx))
    require(np.isfinite(scale).all() and (scale > 0).all(), 'Degenerate action score')
    info['rms'] = scale.tolist()
    return dict(zip(NAMES, (.1*moves/scale).T, strict=True)), info


def paired(folder):
    index, slot, active, x, scores, _, _ = draw_adjustment.paired.load(folder, draw_adjustment.PINS)
    require(scores.shape == (5, N*4, 2, 3) and np.isin(scores[..., 2], [0, 1]).all(),
            'Expected five terminal draws')
    return index, slot, active, x, scores[..., 2]


def score(panel, slots, held):
    """All scheduled games count. Ties and missing forks retain A."""
    index, lane, active, x, wins = panel
    take = index%3 == held
    count = len(range(held, N, 3))
    require(len(slots) == 4 and np.array_equal(index[take], np.tile(np.arange(held, N, 3), 4))
            and np.array_equal(lane[take], np.repeat(np.arange(4), count)), 'Unmatched registrations')
    draws = np.random.default_rng([1436, held]).multinomial(count, np.full(count, 1/count), 10000)
    def estimate(a):
        by_game = a.mean(0).reshape(4, count)*100.
        values = by_game.mean(0)
        return dict(pp=float(values.mean()), paired95=np.quantile(draws@values/count, [.025, .975]).tolist(),
                    learners=by_game.mean(1).tolist(), net=a.sum(1).astype(int).tolist())
    changes, result = {}, {}
    gap = wins[:, take, 1]-wins[:, take, 0]
    for name in NAMES:
        w = np.stack([arm[name] for arm in slots])
        pred = (x[take]*w[lane[take]]).sum(1)
        use = (pred < 0) & active[take]
        changes[name] = gap*use
        result[name] = dict(switches=int(use.sum()), **estimate(changes[name]))
    for other in ('direct2', 'shuffle2', 'immediate', 'model1'):
        result['model2_minus_'+other] = estimate(changes['model2']-changes[other])
    return dict(games=int(take.sum()), active=int(active[take].sum()), scores=result)


def report(folder, *, windows=False):
    data = inputs(folder)
    models = [[fit(data, s, held) for s in range(4)] for held in range(3)]
    panel = paired(folder)
    reports = []
    for held, group in enumerate(models):
        slots, stats = zip(*group, strict=True)
        r = dict(fits=stats, opening=score(panel, slots, held))
        if windows:
            import successor_window
            r['window'] = successor_window.measure(data, slots, held=held)
        reports.append(r)
    return reports


if __name__ == '__main__':
    from argparse import ArgumentParser
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--windows', action='store_true')
    print(json.dumps(report(Path('.neural').resolve(strict=True), **vars(cli.parse_args())),
                     sort_keys=True, allow_nan=False))
