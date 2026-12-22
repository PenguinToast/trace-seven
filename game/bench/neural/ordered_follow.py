"""E1416. Does an ordered opening improve credit on later Runner decisions?

Run ordered_follow.py from operator game/ with CUDA hidden and one BLAS
thread. Uses only the pinned E1232 and E1330 training tables. Scores are
local derivatives at the archived policy. No selector or live model is fit.
Add --context to include E1417's twelve action coordinates.
"""
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require

SEED = 1416
RMS = .1


def archive(folder):
    from menu_context_value import PIN, capture
    from plan_actions import checked
    from plan_fit import PINS

    rows = []
    for slot, pin in enumerate(PINS):
        raw = checked(folder/f'plan-features-e1232-{slot}.npz', pin)
        with np.load(BytesIO(raw), allow_pickle=False) as z:
            part = {k: z[k] for k in ('game', 'turn', 'step', 'n', 'mass', 'selected',
                                      'logged', 'advantage', 'terminal')}
            require(json.loads(z['meta'].item())['slot'] == slot and len(part['mass']) == part['n'].sum()
                    and np.array_equal(np.unique(part['game']), np.arange(430)), 'Wrong training slot')
            part['game'] = slot*430 + part['game']
            rows.append(part)
    data = {k: np.concatenate([p[k] for p in rows]) for k in rows[0]}
    with np.load(BytesIO(checked(folder/capture.FILE, PIN)), allow_pickle=False) as z:
        kind = z['actions'][:, 0]
        require(capture.ACTIONS[0] == 1 and len(kind) == len(data['mass'])
                and ((kind > 0) & (kind < 128)).all() and np.array_equal(z['state'][:, 0], data['turn'])
                and ((np.diff(data['step']) > 0) | (np.diff(data['game']) > 0)).all(),
                'Misaligned E1330 action data')
    # Vocabulary is defined by fitting menus only.
    kinds = np.unique(kind[np.repeat(data['game'] % 430 % 3 != 0, data['n'])])
    require(np.array_equal(np.unique(kind), kinds), 'Unseen kind')
    return dict(data, kind=np.searchsorted(kinds, kind))


def anchors(game, turn):
    """First main this turn for later mains, previous opening for consecutive turns."""
    require(game.ndim == 1 and len(game) and turn.shape == game.shape
            and (np.diff(game) >= 0).all() and ((np.diff(game) > 0) | (np.diff(turn) >= 0)).all(),
            'Unordered games')
    opening = np.r_[True, (np.diff(game) != 0) | (np.diff(turn) != 0)]
    first = np.maximum.accumulate(np.where(opening, np.arange(len(game)), 0))
    consecutive = opening & np.r_[False, (np.diff(game) == 0) & (np.diff(turn) == 1)]
    return dict(within=np.where(opening, -1, first), across=np.where(consecutive, np.roll(first, 1), -1))


def menus(n, kind, mass):
    """Center each kind and log probability over the entire legal menu."""
    p = mass.astype(np.float64)
    start = np.r_[0, n.cumsum()[:-1]]
    require((n > 1).all() and len(kind) == len(p) == n.sum() and (p >= 0).all()
            and (np.add.reduceat(p, start) == 1).all(), 'Invalid probability bins')
    owner = np.repeat(np.arange(len(n)), n)
    x = np.eye(kind.max()+1)[kind]
    logp = np.log(np.where(p > 0, p, 1))
    x = np.column_stack((x, logp))
    x -= np.add.reduceat(p[:, None]*x, start, axis=0)[owner]
    return x, p, start


def interaction(h, residual, symmetric=False):
    m = h.T @ residual
    return (m+m.T)/2 if symmetric else (m-m.T)/2


def directions(x, p, n, draw, history, advantage, fit, learner):
    """Fit direct kind/temperature and lagged scores on fitting registrations."""
    owner = np.repeat(np.arange(len(n)), n)
    w = p*fit[owner]
    start = np.r_[0, n.cumsum()[:-1]]
    gram = x.T @ (w[:, None]*x)
    inverse = np.linalg.pinv(gram, rcond=1e-10, hermitian=True)

    def scaled(score):
        rms = np.sqrt(np.dot(score*w, score)/fit.sum())
        require(np.isfinite(rms) and rms > 1e-12, 'Missing direction')
        return score*(RMS/rms)

    # Estimate the feature Gram matrix under each entire menu. For the
    # return cross-moment use the original random draw's reconstructed bin.
    y = advantage[fit].astype(np.float64)
    played = x[draw[fit]]
    raw = x @ (inverse @ (played.T @ y))
    direct = scaled(raw)
    scores = dict(direct=direct)
    # Residualize each menu's action gradient against the direct fit.
    v = np.add.reduceat((p*raw)[:, None]*x[:, :-1], start, axis=0)
    residual = played[:, :-1]*y[:, None] - v[fit]
    ordered = history[fit]
    shuffled = ordered.copy()
    rng = np.random.default_rng(SEED)
    for slot in np.unique(learner[fit]):
        use = learner[fit] == slot
        shuffled[use] = rng.permutation(ordered[use], axis=0)
    for name, matrix in [('skew', interaction(ordered, residual)),
                         ('symmetric', interaction(ordered, residual, True)),
                         ('shuffle', interaction(shuffled, residual))]:
        # A shuffle only changes the fit. Score all heads on real prefixes.
        lag = np.einsum('ij,ij->i', (history @ matrix)[owner], x[:, :-1])
        lag -= x @ (inverse @ (x.T @ (w*lag)))
        lag = scaled(lag)
        # The direct fit and lagged residual are orthogonal in the fitting
        # policy metric. Allocate one quarter of squared motion to the lag.
        scores[name] = np.sqrt(.75)*direct + .5*lag
    for score in scores.values():
        require(np.allclose(np.add.reduceat(p*score, start), 0, atol=1e-9)
                and abs(np.dot(w*score, score)/fit.sum() - RMS**2) < 1e-9,
                'Uncentered or unequal motion')
    return scores


def summarize(index, learner, scores, y):
    keys, inverse, count = np.unique(index, return_inverse=True, return_counts=True)
    require(np.array_equal(keys, np.arange(0, 430, 3)), 'Missing held registration')
    draws = np.random.default_rng(SEED).multinomial(len(keys), np.full(len(keys), 1/len(keys)), 10000)
    denom = draws @ count

    def report(d):
        value = d*y*1e6
        rows = np.bincount(inverse, weights=value)
        interval = np.quantile((draws @ rows)/denom, [.025, .975])
        return dict(mean=float(value.mean()), interval=interval.tolist(),
                    learners=[float(value[learner == i].mean()) for i in range(4)])

    contrasts = {k: report(scores['skew']-v) for k, v in scores.items() if k != 'skew'}
    return dict(directions={k: float((v*y).mean()*1e6) for k, v in scores.items()},
                skew_minus=contrasts)


def coordinates(z, x, p, n, fit, rank=12):
    """Compress the frozen action readout after removing kind and temperature.

    All projections use only fitting registrations. Held states contribute
    to the centering of their own menus, never to learning the basis.
    """
    require(z.ndim == 2 and len(z) == len(p) == len(x) == n.sum() and fit.shape == n.shape
            and fit.dtype == bool and fit.any() and 0 < rank < z.shape[1], 'Bad action coordinates')
    starts = np.r_[0, n.cumsum()]

    def chunks():
        for j in range(0, len(n), 512):
            end = min(len(n), j+512)
            cut = slice(starts[j], starts[end])
            owners = np.repeat(np.arange(j, end), n[j:end])
            block = z[cut].astype(np.float64)
            center = np.add.reduceat(p[cut, None]*block, starts[j:end]-starts[j], axis=0)
            yield cut, block-center[owners-j], fit[owners]

    gram = np.zeros((z.shape[1]+x.shape[1],)*2)
    for cut, delta, active in chunks():
        joined = np.column_stack((x[cut], delta))[active]
        gram += joined.T @ (joined*p[cut][active, None])
    gram /= fit.sum()
    d = x.shape[1]
    adjust = np.linalg.pinv(gram[:d, :d], rcond=1e-10, hermitian=True) @ gram[:d, d:]
    residual = gram[d:, d:] - gram[d:, :d] @ adjust
    values, basis = np.linalg.eigh((residual+residual.T)/2)
    require(values[-rank] > 1e-9, 'Insufficient residual variation')
    retained = float(values[-rank:].sum()/values.sum())
    # Unit total expected squared norm, independent of retained dimension.
    scaled = basis[:, -rank:]/np.sqrt(rank*values[-rank:])
    out = np.empty((len(p), rank))
    for cut, delta, _ in chunks():
        out[cut] = (delta-x[cut] @ adjust) @ scaled
    w = p*np.repeat(fit, n)/fit.sum()
    require(np.allclose(np.add.reduceat(p[:, None]*out, starts[:-1], axis=0), 0, atol=1e-9)
            and np.max(np.abs(x.T @ (out*w[:, None]))) < 1e-8
            and np.allclose(out.T @ (out*w[:, None]), np.eye(rank)/rank, atol=1e-8),
            'Changed normalization or residualization')
    return np.column_stack((x[:, :-1], out, x[:, -1])), retained


def study(folder, *, context=False):
    data = archive(folder)
    n, game = data['n'], data['game']
    x, p, start = menus(n, data['kind'], data['mass'])
    draw, logged = (start+data[key] for key in ('selected', 'logged'))
    require((p[draw] > 0).all() and all(((a >= start) & (a < start+n)).all() for a in (draw, logged)),
            'Out-of-menu decision')
    result = dict(menus=len(n), actions=len(p), kinds=x.shape[1]-1, different=int((draw != logged).sum()))
    if context:
        from plan_fit import sources
        frozen, _ = sources(folder)
        require(all(np.array_equal(frozen[k], data[k]) for k in ('game','turn','n'))
                and np.array_equal(frozen['p'], p), 'Different readout rows')
        x, result['retained'] = coordinates(frozen['z'], x, p, n, game % 430 % 3 != 0)
        del frozen
    for phase, prior in anchors(game, data['turn']).items():
        use = prior >= 0
        require((prior[use] < np.flatnonzero(use)).all()
                and np.array_equal(game[prior[use]], game[use]), 'Bad opening history')
        # Use the actual executed opening even if the reconstructed CPU draw
        # picked another interval. Never consult the current sampled move.
        history = x[logged[prior[use]], :-1]
        learner, index = divmod(game[use], 430)
        fit = index % 3 != 0
        active = np.repeat(use, n)
        offsets = start[use] - np.r_[0, n[use].cumsum()[:-1]]
        scores = directions(x[active], p[active], n[use], draw[use]-offsets, history,
                            data['advantage'][use], fit, learner)

        def check(choice, label):
            picked = (choice[use]-offsets)[~fit]
            return summarize(index[~fit], learner[~fit], {k: v[picked] for k, v in scores.items()},
                             data[label][use][~fit])

        result[phase] = dict(fit=int(fit.sum()), held=int((~fit).sum()),
                             changed=int((draw[use][~fit] != logged[use][~fit]).sum()),
                             advantage=check(draw, 'advantage'), logged=check(logged, 'advantage'),
                             terminal=check(draw, 'terminal'))
    return result


if __name__ == '__main__':
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Use CPU only')
    from argparse import ArgumentParser
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('--context', action='store_true', help='E1417, add residual action features')
    result = study(Path('.neural').resolve(), **vars(parser.parse_args()))
    print(json.dumps(result, sort_keys=True, allow_nan=False))
