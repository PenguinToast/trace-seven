"""E874. Can a second policy draw and hindsight reduce credit noise?

From game/ run the CPU training Python with one BLAS thread and CUDA hidden.
Read the frozen E588 training tables only. No new rollouts, optimizer updates
to the playing policy, evaluation opponents or privileged policy inputs.
"""
from dataclasses import dataclass
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from menu_gradient import PINS, reply
from paired_credit import advantage

SEED = 874
DRAWS = 4000
HORIZONS = (1, 2, 4, 8)


@dataclass
class Sample:
    group: np.ndarray
    x: np.ndarray
    y: np.ndarray
    future: np.ndarray


def path(value, z):
    """Construct future-exclusive targets on one voluntary history. Use terminal padding."""
    n = len(value)
    require(n and abs(z) == 1 and (np.abs(value) <= 1).all(), 'Bad result or forecast')
    changes = [np.r_[value[h:], np.full(min(n, h), z)]-value for h in HORIZONS]
    return np.column_stack((advantage(value, z), z-value, *changes))


def sample(tables, seat, lane, *, extra=None):
    keys = reply.games(lane)
    rows = []
    for index, jobs in enumerate(tables):
        data = jobs[lane]
        for k, game in enumerate(keys):
            ids = np.flatnonzero((data['game'] == game) & (data['seat'] == seat))
            result = data['z'][ids]
            require(len(ids) and (data['count'][ids] > 1).all() and (result == result[0]).all(),
                    'Expected voluntary rows and one result per game')
            trajectory = path(data['v'][ids].astype(float), result[0])
            if extra is not None:
                trajectory = np.column_stack((trajectory, extra(index, lane, ids)))
            rows.append((np.full(len(ids), k), data['chosen'][ids], data['draw'][ids], trajectory))
    return Sample(*(np.concatenate(part) for part in zip(*rows, strict=True)))


def log_odds(diff, features, weight):
    # The score must reverse when the two legal draws swap. There is no
    # order feature. Equal action readouts always have posterior one half.
    return ((diff @ weight)*features).sum(1)


def fit(diff, history, train, test):
    """Ridge logistic contrast. The actual action is stored on the left.

    An antisymmetric logit makes the loss identical if we also explicitly
    add all reversed pairs, flipping the labels. Normalize on fit rows only.
    """
    require(not np.any(train & test) and train.any() and test.any(), 'Overlapping or empty partition')
    d = torch.as_tensor(diff, dtype=torch.float32)
    u = torch.as_tensor(history, dtype=torch.float32)
    d = d/d[train].square().mean().sqrt().clamp_min(1e-6)
    u = (u/u[train].square().mean(0).sqrt().clamp_min(1e-6)).clamp(-6, 6)
    weight = torch.zeros((d.shape[1], u.shape[1]), requires_grad=True)
    opt = torch.optim.LBFGS([weight], max_iter=24, line_search_fn='strong_wolfe')
    a, b = d[train], u[train]

    def closure():
        opt.zero_grad(set_to_none=True)
        score = log_odds(a, b, weight)
        loss = torch.nn.functional.softplus(-score).mean() + .01*weight.square().sum()
        loss.backward()
        return loss

    opt.step(closure)
    with torch.no_grad():
        result = log_odds(d[test], u[test], weight).double().numpy()
    require(np.isfinite(result).all(), 'Non-finite posterior')
    return result


def candidates(x, y, score):
    """Approximate conditional means for two draws, before multiplying by credit.

    The midpoint alone is a noise control. With the true posterior and
    exact independent draws, the expected difference between the factual
    and spare gradients equals the expected factual gradient. Learned
    odds and the FP32 reconstruction can invalidate this identity.
    """
    delta = np.tanh(score*.5)[:, None]*(x-y)
    mid = .5*(x+y)
    return {'ordinary': x, 'midpoint': mid, 'posterior': mid+.5*delta, 'contrast': delta}


def direction(s, scores):
    credit = s.future[:, 0]
    vectors = {}
    for name, rows in candidates(s.x, s.y, scores).items():
        vector = credit @ rows
        scale = np.sqrt(np.mean((s.y @ vector)**2))
        require(scale > 0 and np.isfinite(scale), 'No policy signal')
        vectors[name] = vector/scale
    return vectors


def aggregate(s, series):
    return np.bincount(s.group, weights=series, minlength=54)


def readout(train, test, *, extended=False):
    """Never train the posterior, its scale, or the direction on the outer test lane."""
    n = len(np.unique(train.group))
    require(n == len(np.unique(test.group)) == 54, 'Expected two 54-registration lanes')
    inner = (np.random.default_rng(SEED).permutation(n) % 3)[train.group]
    diff = train.x-train.y
    inner_scores = np.zeros(len(inner))
    for fold in range(3):
        hold = inner == fold
        inner_scores[hold] = fit(diff, train.future, ~hold, hold)
    vectors = direction(train, inner_scores)
    # Predict outer action identity separately. Include a no-hindsight
    # control for archived BF16 choice versus FP32 secondary draws.
    merged = np.concatenate((diff, test.x-test.y))
    block = np.arange(len(merged)) < len(diff)
    both = np.concatenate((train.future, test.future))
    stats = {'n': aggregate(test, np.ones(len(test.x)))}
    targets = {'path': both}
    if not extended:
        targets.update(blind=np.ones((len(merged), 1)), outcome=both[:, 1:2])
    for name, features in targets.items():
        score = fit(merged, features, block, ~block)
        stats[name] = aggregate(test, np.log(2.)-np.logaddexp(0., -score))
    for name, vector in vectors.items():
        # Hold-out gradients always use the actual chosen move. No inferred
        # posterior enters the evaluation, even for the contrast estimator.
        step = test.x @ vector
        stats[name+'_actor'] = aggregate(test, step*test.future[:, 0])
        stats[name+'_terminal'] = aggregate(test, step*test.future[:, 1])
        stats[name+'_rms2'] = aggregate(test, (test.y @ vector)**2)
    return stats


def results(lanes):
    rng = np.random.default_rng(SEED)
    values = {}
    for stats in lanes:
        count = len(stats['n'])
        weights = np.vstack([np.ones(count), rng.multinomial(count, [1/count]*count, size=DRAWS)])
        for name, v in stats.items():
            values[name] = values.get(name, 0) + weights @ v
    n = values.pop('n')
    for name in ('path', 'outcome'):
        if 'blind' in values:
            values[name+'_less_blind'] = values[name]-values['blind']
    for kind in ('actor', 'terminal'):
        for name in ('midpoint', 'posterior', 'contrast'):
            values[name+'_gain_'+kind] = values[name+'_'+kind]-values['ordinary_'+kind]
    summary = {}
    for name, v in values.items():
        score = np.sqrt(v/n) if name.endswith('_rms2') else 1000*v/n
        summary[name] = [float(score[0]), *np.quantile(score[1:], [.025, .975])]
    return dict(choices=int(n[0]), estimates=summary,
                by_lane=[{k: 1000*v.sum()/s['n'].sum() for k, v in s.items()
                          if k != 'n' and not k.endswith('_rms2')} for s in lanes])


def report():
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    require(not torch.cuda.is_available(), 'Hide CUDA for the CPU diagnostic')
    require(not np.intersect1d(reply.games(0), reply.games(1)).size, 'Repeated registrations')
    tables = [reply.read(job, reply.DEST/(job+'.npz'), pin)[0] for job, pin in PINS.items()]
    out = dict(pins=PINS, seed=SEED, horizons=HORIZONS, training_games=432, draws=DRAWS)
    for seat, name in enumerate(reply.SIDES):
        lanes = [sample(tables, seat, lane) for lane in (0, 1)]
        out[name] = results([readout(lanes[1-i], lanes[i]) for i in range(2)])
    return out


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
