"""E937. Can previous policy draws reduce whole-game credit noise?

Run score_history.py from the operator game/ with the CPU Python, -IB and
one BLAS thread. Fit only on E510 and measure on the four E516 siblings
and four later E916 midpoint policies. Use centered sibling scores and
centered midpoint drift respectively. No game replay or optimization.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from critic_innovation import PIN, interval
from game_baseline import features, NAMES, RIDGE
from paired_credit import advantage
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load, require


def history(value, score, mass):
    """Prior scores over the preceding eight moves and the entire seat prefix.

    Normalize by conditional second moments of those same draws. Freeze all
    moving-policy parameters before the rollout. No feature sees today's draw.
    """
    require(value.shape == score.shape == mass.shape and np.all(mass >= 0), 'Invalid score history')
    cumulative = np.vstack((np.zeros(3), np.cumsum(
        np.column_stack((score, mass, score*value)), axis=0)[:-1]))
    fields = []
    for width in (8, len(value)):
        total, variance, before = (cumulative-cumulative[np.maximum(0, np.arange(len(value))-width)]).T
        sigma = np.sqrt(np.maximum(variance, 1e-12))
        z = np.clip(total/sigma, -3., 3.)
        change = np.clip((value*total-before)/sigma, -3., 3.)
        fields.extend((z, value*z, change))
    return np.column_stack(fields)


def game(rows, side, fits=None, *, recent=False, cheap=False):
    a = rows[(rows[:, 1] == side) & (rows[:, 3 if recent else 2] > 1)]
    require(len(a) and np.isfinite(a).all() and np.all(a[:, 0] == a[0, 0])
            and a[0, 4] in (-1, 1) and np.all(a[:, 4] == a[0, 4])
            and (not recent or np.all(np.diff(a[:, 2]) > 0)), 'Invalid seat history')
    v, result = a[:, 5], a[0, 4]
    score, mass = a[:, (6, 8) if recent else (8, 10)].T
    prior = history(v, a[:, 7], a[:, 10]) if cheap else history(v, score, mass)
    phi = np.column_stack((features(v, a[:, 3 if recent else 2]), prior))
    y = np.column_stack((advantage(v, result), result-v))
    if fits is None:
        return score @ np.column_stack((phi, y))
    # Every policy uses the original direction for measurement, even if the
    # intervention uses past centered logits without an old policy network.
    k = len(NAMES)
    short, extended = fits[side]
    values = np.stack((y, y-phi[:, :k] @ short, y-phi @ extended), axis=-1)
    terms = values*score[:, None, None]
    return np.stack((terms.sum(0), np.square(terms).sum(0)))


def fit(rows):
    """E731's game fit projected onto an independent sibling change."""
    x, y = rows[:, :-2], rows[:, -2:]
    gram = x.T @ x
    require(np.all(np.diag(gram) > 0), 'Empty feature')
    return np.linalg.solve(gram+RIDGE*np.diag(np.diag(gram)), x.T @ y)


def train(rows):
    design = rows.reshape(-1, 2, rows.shape[-1])
    k = len(NAMES)
    return [(fit(np.column_stack((a[:, :k], a[:, -2:]))), fit(a)) for a in design.transpose(1, 0, 2)]


def recent(path, fits, *, refit=False):
    """Optional sensitivity check. Omit each opening from all four learners."""
    if refit:
        require(fits is None, 'Unexpected coefficients')
        designs = recent(path, None)
        folds = [[train(np.delete(design, j, axis=1)) for j in range(design.shape[1])]
                 for design in designs]
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == PIN, 'Changed E916 capture')
    lanes = []
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        require(tuple(data['columns']) == ('game', 'seat', 'time', 'choices', 'result', 'value',
                                           'move', 'scale', 'mm', 'ms', 'ss'), 'Wrong drift schema')
        for i in range(4):
            rows = data[f'lane{i}']
            ids, starts = np.unique(rows[:, 0], return_index=True)
            require(np.array_equal(ids, np.arange(2, GAMES, 5)) and np.all(np.diff(rows[:, 0]) >= 0)
                    and np.all(rows[:, 3] > 1), 'Wrong registrations')
            groups = np.split(rows, starts[1:])
            lanes.append([[[game(group, side, folds[cheap][j] if refit else fits,
                                 recent=True, cheap=cheap) for side in (0, 1)]
                           for j, group in enumerate(groups)] for cheap in (False, True)])
    return np.stack(lanes, axis=1)


def compare(lanes, draws):
    """Ratios to the ordinary projected variance. Recenter within each lane.

    Match both estimators to the ordinary projected row RMS per draw and
    lane. Report differences in points of ordinary whole-game variance.
    No scale is used to fit or play.
    """
    whole, matched = [], []
    for lane in lanes:
        sums, energy = lane[:, 0], lane[:, 1]
        var = draws @ (sums*sums) - (draws @ sums)**2 / len(sums)
        norm = draws @ energy
        require(np.all(var > 0) and np.all(norm > 0), 'Degenerate direction')
        whole.append(var/var[:, :1])
        matched.append((var/norm)/(var/norm)[:, :1])
    plain, extra = np.mean(whole, axis=0)[:, 1:].T
    ratios = np.array(matched)
    change = 100*(ratios[:, :, 2]-ratios[:, :, 1])
    if len(draws) == 1:
        # Coefficients vary by holdout. Do not treat them as fixed for intervals.
        return dict(plain_pct=100*(plain[0]-1), history_pct=100*(extra[0]-1),
                    matched_vs_ordinary_pct=100*(ratios[:, 0, 2].mean()-1),
                    matched_vs_plain_pct=change[:, 0].mean())
    return dict(plain_pct=interval(100*(plain-1)), history_pct=interval(100*(extra-1)),
                history_vs_plain_pct=interval(100*(extra-plain)),
                matched_vs_ordinary_pct=interval(100*(ratios[:, :, 2].mean(0)-1)),
                matched_vs_plain_pct=interval(change.mean(0)), lane_changes=change[:, 0].tolist())


def report(root):
    folder = root/'update-e510'
    fits = train(load(folder, ORDERED, measure=game))
    older = load(folder, SOURCES['cloud-curve-e398'], measure=lambda a, i: game(a, i, fits))
    path = root/'drift-e916.npz'
    drift, cheap = recent(path, fits)
    fresh, logit = recent(path, None, refit=True)
    result = {}
    for name, rows, n in [('E516', older, GAMES), ('E916', drift, 86), ('E916_logit', cheap, 86),
                          ('refit', fresh, 86), ('refit_logit', logit, 86)]:
        require(rows.shape == (4, n, 2, 2, 2, 3), 'Incomplete analysis')
        rng = np.random.default_rng(937)
        boot = rng.multinomial(n, np.full(n, 1/n), size=0 if name.startswith('refit') else 4000)
        draws = np.vstack((np.ones(n, dtype=int), boot))
        result[name] = {seat: {label: compare(rows[:, :, i, :, j], draws)
                               for j, label in enumerate(('actor', 'terminal'))}
                        for i, seat in enumerate(SIDES)}
    return result


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), allow_nan=False, indent=2))
