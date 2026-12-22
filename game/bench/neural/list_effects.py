"""E1449. Paired, per-seat effects of showing each registered list in play."""
import numpy as np

from cache_strength import require, resample
import deficit_transfer as transfer


ARMS = ('open', 'own', 'opposing', 'neither', 'anonymous')
FIELD = ('medium', 'guarded', 'past', 'hard')
GROUPS = {'transfer': (0, 1, 2), **{name: (i,) for i, name in enumerate(FIELD)}}


def _estimate(point, paired, crossed):
    return dict(pp=float(point), paired95=np.quantile(paired, [.025, .975]).tolist(),
                family95=np.quantile(crossed, [.025, .975]).tolist())


def analyze(wins, keys, difficulty=None):
    """Lexical registration, learner A0/A1/B0/B1, FIELD, ARMS. Effects in points.

    Own and opposing are the marginal benefits of visibility, averaging
    equally over visibility of the other list. The anonymous arm retains
    both lists' counts. It is outside the two-by-two design.
    """
    x = np.asarray(wins)
    require(x.shape == (144, 4, 4, 5) and x.dtype.kind in 'biu' and np.isin(x, [0, 1]).all()
            and len(keys) == 144 and list(keys) == sorted(keys), 'Incomplete or unordered registration experiment')
    if difficulty is not None:
        transfer.design(keys)
        require(len(difficulty) == 2, 'Expected own and opposing difficulty scores')
    draws = resample(keys, draws=8000)
    results = {}
    cells = {'own': [], 'opposing': []}
    for name, indices in GROUPS.items():
        field = np.take(x, indices, axis=2)
        both, own, opposing, neither, anonymous = np.moveaxis(100*field.mean(2), -1, 0)
        values = dict(own=((both-opposing)+(own-neither))/2,
                      opposing=((both-own)+(opposing-neither))/2,
                      open_minus_neither=both-neither, open_minus_anonymous=both-anonymous,
                      interaction=both-own-opposing+neither, own_minus_opposing=own-opposing)
        y = np.column_stack([delta.mean(1) for delta in values.values()])
        paired, crossed = (w @ y for w in draws)
        effects = {}
        for i, (key, delta) in enumerate(values.items()):
            stat = _estimate(delta.mean(), paired[:, i], crossed[:, i])
            effects[key] = dict(**stat, by_learner=delta.mean(0).tolist())
            if key in cells:
                cells[key].append(y[:, i])
        counts = dict(zip(ARMS, field.sum((0, 1, 2)).tolist(), strict=True))
        results[name] = dict(n_each=field[..., 0].size, wins=counts, effects=effects, slopes={})
    if difficulty is not None:
        # Fixed discovery SD, refit intercept and slope on each paired draw.
        weights = np.vstack((np.full(144, 1/144), *draws))
        for key, score in zip(cells, difficulty, strict=True):
            y = np.column_stack(cells[key])
            slopes = transfer.gradients(np.asarray(score, dtype=float), y, weights)
            for group, column in zip(results.values(), slopes.T, strict=True):
                paired, crossed = np.split(column[1:], 2)
                group['slopes'][key] = _estimate(column[0], paired, crossed)
    return results
