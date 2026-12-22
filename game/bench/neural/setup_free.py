"""E1431. Does whole-turn credit require another simulation?

From operator game/ run setup_free.py in E1430's CPU environment.
Do three fits per learner. Keep fits and all their scoring rows disjoint
within each rotation. Report each rotation separately, as their fits overlap.
"""
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import setup_window as trial

setup = trial.setup
study = setup.study
ARMS = ('scheduled_gae', 'scheduled_three', 'scheduled_pair',
        'all_gae', 'all_one', 'all_two', 'all_three', 'all_terminal')


def horizon(turns, residual, h):
    """Change of value from each decision to the first main at or after t+h."""
    require(len(turns) == len(residual) and (np.diff(turns) >= 0).all()
            and type(h) is int and h > 0, 'Bad horizon')
    end = np.searchsorted(turns, turns+h)
    return residual-np.r_[residual, 0.][end]


def fit(games, menus, slot, held):
    updates = np.zeros((len(ARMS), 192))
    fisher = np.zeros((192, 192))
    used = scheduled = fallback = 0
    for i, (game, m) in enumerate(zip(games, menus, strict=True)):
        if i%3 == held:
            continue
        turn, x, p, logged, _, gae, residual = game
        # Every scheduled setup action is eligible, whether the game
        # eventually reaches that fork or not.
        target = setup.opening_pairs.target(slot, i)
        eligible = turn == target-1
        short, medium, long = [horizon(turn, residual, h) for h in (1, 2, 3)]
        expanded = long.copy()
        if m is not None:
            root = np.flatnonzero(turn >= target)[0]
            require(turn[root] == target, 'Delayed fork needs the ordinary fallback')
            win = m.before+residual[root]
            require(min(abs(win), abs(win-1)) < 1e-5, 'Mismatched outcome')
            expanded[eligible] = residual[eligible]+setup.paired(m)[1]-round(win)
        else:
            fallback += int(eligible.sum())
        w = np.stack((eligible*gae, eligible*long, eligible*expanded, gae, short, medium, long, residual))
        for j in np.flatnonzero(turn <= max(trial.STARTS)):
            f = x[j]-p[j]@x[j]
            updates += w[:, j, None]*f[logged[j]]
            fisher += (f.T*p[j])@f
            used += 1
            scheduled += int(eligible[j])
    size = np.einsum('ai,ij,aj->a', updates, fisher/used, updates)
    require(np.isfinite(size).all() and (size > 0).all(), 'Invalid scale')
    return updates*(study.RMS/np.sqrt(size))[:, None], [scheduled, fallback, used]


def observations(folder, slot, menus):
    # Include the E1429 alignment audit of every root, including the
    # held fold and the original no-fork coverage.
    setup.prefix(folder, slot, menus)
    raw = study.fork_control.paired.visible.checked(
        folder/f'plan-features-e1232-{slot}.npz', setup.plan_fit.PINS[slot])
    with np.load(BytesIO(raw), allow_pickle=False) as archive:
        d = {k: archive[k] for k in archive}
    off = np.r_[0, d['n'].cumsum()]
    games = []
    for i in range(study.N):
        idx = np.flatnonzero(d['game'] == i)
        fields = [[d[k][off[j]:off[j+1]].astype(float) for j in idx] for k in ('feature', 'mass')]
        games.append((d['turn'][idx], *fields, d['logged'][idx], d['selected'][idx],
                      d['advantage'][idx].astype(float)/2, d['terminal'][idx].astype(float)/2))
    return games


def evaluate(games, menus, slot, held):
    moves, counts = fit(games, menus, slot, held)
    scores = []
    for i, game in enumerate(games):
        if i%3 != held:
            continue
        turn, x, p, _, chosen, _, residual = game
        ratios = np.ones((len(turn), len(ARMS)))
        for j in np.flatnonzero(turn <= max(trial.STARTS)+1):
            ratios[j] = trial.likelihood(p[j], x[j], chosen[j], moves)
        runs = [trial.integrate(turn, ratios, residual, start) for start in trial.STARTS]
        scores.append(np.stack(runs))
    return np.stack(scores), counts


def summarize(results, held):
    data = np.stack([r[0] for r in results])
    score, weight = data[:, :, :, 0].mean(2)*100, data[:, :, :, 1]
    n = len(range(held, study.N, 3))
    require(score.shape == (4, n, len(ARMS), len(trial.NAMES)) and np.isfinite(data).all(),
            'Unmatched folds')
    weights = np.random.default_rng([1431, held]).multinomial(n, np.full(n, 1/n), 10000)

    def estimate(x):
        y = x.mean(0)
        return dict(pp=float(y.mean()), paired95=np.quantile(weights@y/n, [.025, .975]).tolist(),
                    learners=x.mean(1).tolist())

    effects = {}
    for name in ('turn', 'both'):
        g = dict(zip(ARMS, score[:, :, :, trial.NAMES.index(name)].transpose(2, 0, 1), strict=True))
        for a, b in (('scheduled_pair', 'scheduled_three'), ('all_three', 'scheduled_pair'),
                     ('all_three', 'all_gae'), ('all_three', 'scheduled_three')):
            g[a+'_minus_'+b] = g[a]-g[b]
        effects[name] = {k: estimate(v) for k, v in g.items()}
    return dict(n=n, counts=np.sum([r[1] for r in results], axis=0).tolist(),
                peak=float(weight.max()), effects=effects)


def report(folder):
    folds = [[], [], []]
    for slot, menus in enumerate(study.sustain(folder)):
        games = observations(folder, slot, menus)
        for held in range(3):
            folds[held].append(evaluate(games, menus, slot, held))
        del games
    return [summarize(records, held) for held, records in enumerate(folds)]


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve(strict=True)), sort_keys=True, allow_nan=False))
