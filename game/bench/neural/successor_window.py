"""E1437. Score E1436 directions over whole held Runner turns.

The caller supplies the E1232 data with signed terminal residuals,
and four separately fitted direction tables for one held fold. As in
E1430, interventions change probabilities of the archived CPU draw bins.
"""
import numpy as np

from checkpoint_window import require
import setup_window as windows


PHASES = ('turn', 'next', 'both')
CONTRASTS = (('model2', 'direct2'), ('shuffle2', 'direct2'), ('model2', 'shuffle2'))
N = 430


def _slices(data):
    game, match, turn, n, chosen = (data[k] for k in ('game', 'match', 'turn', 'n', 'chosen'))
    require(game.ndim == 1 and all(v.shape == game.shape and np.issubdtype(v.dtype, np.integer)
            for v in (game, match, turn, n, chosen)) and np.all(np.diff(game) >= 0)
            and np.array_equal(np.unique(game), np.arange(4*N)) and (game % N == match).all()
            and (turn > 0).all() and ((np.diff(game) > 0) | (np.diff(turn) >= 0)).all()
            and (n > 1).all() and (chosen >= 0).all() and (chosen < n).all(),
            'Invalid game, registration or menu order')
    off = np.r_[0, n.cumsum()]
    require(data['z'].shape == (off[-1], 192) and data['p'].shape == (off[-1],)
            and data['terminal'].shape == game.shape and (np.abs(data['terminal']) <= 2).all(),
            'Missing features or signed terminal residuals')
    return off, np.searchsorted(game, np.arange(4*N+1))


def measure(data, slots, *, held, phase=None, extra=()):
    require(type(held) is int and 0 <= held < 3 and len(slots) == 4 and
            all(slot.keys() == slots[0].keys() for slot in slots)
            and {'model2', 'shuffle2', 'direct2'} <= slots[0].keys(), 'Unmatched folds or directions')
    labels = sorted(slots[0])
    moves = np.asarray([[slot[k] for k in labels] for slot in slots], dtype=float)
    if phase is None:
        phase = np.zeros(len(data['n']), dtype=int)
        moves = moves[:, :, None, :]
    require(phase.shape == data['n'].shape and np.issubdtype(phase.dtype, np.integer)
            and moves.ndim == 4 and moves.shape[:2] == (4, len(labels)) and moves.shape[-1] == 192
            and np.isfinite(moves).all() and (phase >= 0).all() and (phase < moves.shape[2]).all(),
            'Invalid directions or public phase')
    off, edges = _slices(data)
    indices = range(held, N, 3)
    n = len(indices)
    result = np.empty((4, n, len(windows.STARTS), 2, len(labels), len(windows.NAMES)))
    rows = 0
    for slot in range(4):
        for j, registration in enumerate(indices):
            game = slot*N+registration
            first, end = edges[game:game+2]
            turn = data['turn'][first:end]
            count = int(np.searchsorted(turn, max(windows.STARTS)+1, side='right'))
            # Reweight the reconstructed draw interval even when the GPU
            # executed another action. No logged action is used for scoring.
            ratios = np.empty((count, len(labels)))
            for t in range(count):
                k = first+t
                menu = slice(off[k], off[k+1])
                ratios[t] = windows.likelihood(data['p'][menu].astype(float),
                                               data['z'][menu].astype(float),
                                               data['chosen'][k], moves[slot, :, phase[k]])
            rows += count
            residual = data['terminal'][first:first+count].astype(float)/2
            for pos, start in enumerate(windows.STARTS):
                result[slot, j, pos] = windows.integrate(turn[:count], ratios, residual, start)
    require(np.isfinite(result).all() and (result[:, :, :, 1] > 0).all(), 'Invalid likelihood')
    # All six starts, including empty windows, and all four learners
    # stay together on every registration draw. Intervals condition on fits.
    draws = np.random.default_rng([1437, held]).multinomial(n, np.full(n, 1/n), 10000)
    effects = 100*result[:, :, :, 0].mean(2)
    scores, weights, samples = {}, {}, {}

    def estimate(x):
        y = x.mean(0)
        loo = (y.sum()-y)/(n-1)
        return dict(pp=float(y.mean()), paired95=np.quantile(draws@y/n, [.025, .975]).tolist(),
                    learners=x.mean(1).tolist(), omit=[float(loo.min()), float(loo.max())])

    for i, name in enumerate(labels):
        current, weights[name] = {}, {}
        for phase in PHASES:
            col = windows.NAMES.index(phase)
            current[phase] = effects[:, :, i, col]
            w = result[:, :, :, 1, i, col]
            # Concentration only. Overlapping windows are not independent samples.
            weights[name][phase] = dict(mean=float(w.mean()), min=float(w.min()), peak=float(w.max()),
                                        ess_fraction=float(w.mean()**2/np.mean(w*w)))
        current['across'] = current['both']-current['turn']-current['next']
        samples[name] = current
        scores[name] = {k: estimate(v) for k, v in current.items()}
    for a, b in (*CONTRASTS, *extra):
        key = a+'_minus_'+b
        require(key not in scores, 'Reserved score name')
        scores[key] = {k: estimate(v-samples[b][k]) for k, v in samples[a].items()}
    return dict(registrations=n, games=n*4, rows=rows, windows=n*4*len(windows.STARTS),
                scores=scores, weights=weights)
