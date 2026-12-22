"""E1438. Cross two- and one-round directions on held ordinary draws.

The first letter of each fixed-horizon policy names the direction on the
starting turn, the second letter on the next turn. The rolling controls
retain their two-round direction at every eligible decision.
"""
import numpy as np

from checkpoint_window import require
import successor_window as prior
from setup_window import STARTS, NAMES, integrate, likelihood


DIRECTIONS = ('model2', 'soft2', 'model1', 'soft1')
POLICIES = ('MM', 'MS', 'SM', 'SS', 'rolling_model', 'rolling_soft')
LEFT = [0, 0, 1, 1, 0, 1]
RIGHT = [2, 3, 2, 3, 0, 1]


def cross(turn, ratios, residual, start):
    """Combine disjoint turn integrals, including the previous likelihood.

    For turn estimates u and v, the two-turn estimate is u + W_first*v.
    The second round's separately centered increments thus inherit the
    first round's entire likelihood, even across intervening prompts.
    """
    require(ratios.shape == (len(turn), len(DIRECTIONS)), 'Unknown continuation choices')
    gains, weights = integrate(turn, ratios, residual, start)
    t, n, b = (NAMES.index(k) for k in prior.PHASES)
    u, v = gains[LEFT, t], gains[RIGHT, n]
    w, z = weights[LEFT, t], weights[RIGHT, n]
    joint = u+w*v
    # For a rolling policy, verify each window against E1437's sequential
    # integration before aggregating registrations, including skipped turns.
    require(np.allclose(joint[-2:], gains[:2, b], rtol=1e-10, atol=1e-12)
            and np.allclose((w*z)[-2:], weights[:2, b], rtol=1e-10, atol=1e-12),
            'Rolling likelihood differs from E1437')
    return np.column_stack((u, v, joint)), np.column_stack((w, z, w*z))


def measure(data, slots, *, held):
    require(type(held) is int and held in range(3) and len(slots) == 4
            and all(set(DIRECTIONS) <= slot.keys() for slot in slots), 'Unmatched policies or split')
    moves = np.asarray([[s[name] for name in DIRECTIONS] for s in slots], dtype=float)
    require(moves.shape == (4, 4, 192) and np.isfinite(moves).all(), 'Invalid action directions')
    off, edges = prior._slices(data)
    indices = range(held, prior.N, 3)
    n = len(indices)
    result = np.empty((4, n, len(STARTS), 2, len(POLICIES), len(prior.PHASES)))
    rows = 0
    for slot in range(4):
        for j, i in enumerate(indices):
            game = prior.N*slot+i
            first, end = edges[game:game+2]
            end = first+np.searchsorted(data['turn'][first:end], max(STARTS)+1, side='right')
            turn = data['turn'][first:end]
            residual = data['terminal'][first:end].astype(float)/2
            ratios = np.empty((len(turn), len(DIRECTIONS)))
            for t, k in enumerate(range(first, end)):
                menu = slice(off[k], off[k+1])
                ratios[t] = likelihood(data['p'][menu].astype(float), data['z'][menu].astype(float),
                                       data['chosen'][k], moves[slot])
            rows += len(turn)
            for pos, start in enumerate(STARTS):
                result[slot, j, pos] = cross(turn, ratios, residual, start)
    require(np.isfinite(result).all() and (result[:, :, :, 1] > 0).all(), 'Invalid window likelihood')

    draws = np.random.default_rng([1438, held]).multinomial(n, np.full(n, 1/n), 10000)
    def estimate(x):
        y = x.mean(0)
        loo = (y.sum()-y)/(n-1)
        return dict(pp=float(y.mean()), paired95=np.quantile(draws@y/n, [.025, .975]).tolist(),
                    learners=x.mean(1).tolist(), omit=[float(loo.min()), float(loo.max())])

    # Average all starts before resampling. The same registration's four
    # learners and every policy variant share each bootstrap multiplicity.
    values = 100*result[:, :, :, 0].mean(2)
    cells = dict(zip(POLICIES, np.moveaxis(values, 2, 0), strict=True))
    cells['SS_minus_MM'] = cells['SS']-cells['MM']
    cells['rolling_soft_minus_model'] = cells['rolling_soft']-cells['rolling_model']
    scores = {name: {phase: estimate(x[:, :, k]) for k, phase in enumerate(prior.PHASES)}
              for name, x in cells.items()}
    interaction = cells['SS']-cells['SM']-cells['MS']+cells['MM']
    scores['interaction'] = dict(both=estimate(interaction[:, :, prior.PHASES.index('both')]))
    weights = {}
    for i, name in enumerate(POLICIES):
        weights[name] = {}
        for k, phase in enumerate(prior.PHASES):
            w = result[:, :, :, 1, i, k]
            weights[name][phase] = dict(mean=float(w.mean()), min=float(w.min()), peak=float(w.max()),
                                        ess_fraction=float(w.mean()**2/np.mean(w*w)))
    return dict(registrations=n, games=n*4, rows=rows, windows=n*4*len(STARTS),
                scores=scores, weights=weights)
