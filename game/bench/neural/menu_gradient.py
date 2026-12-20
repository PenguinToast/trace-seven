"""E752. Test a direct interaction between each move and the rest of its menu.

From game/ run menu_gradient.py with one BLAS thread. Existing E588 data
only. No optimizer, neural inference, simulator or evaluation opponents.
"""
from dataclasses import dataclass
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from paired_credit import advantage
import reply_forecast as reply


PINS = {
    'ppo-428-a': '4351cddc0c5c42beae3f41da060fd43b39b25f89cc84d86b81fe1296010d2722',
    'ppo-428-b': '961c407b5e4f8dc9ecdd2f72ee1220e980929ef8c5970658cb9dc045770c27a3',
    'curve-a': '8e0fa666b1e00f147193555fb890689bb9e400353aed283a599c3854f455321c',
    'curve-b': '4fcef8a40c57fbbdb92d9901bec9b29425e429b2af2f2da063776a925b3675c0',
}
ARMS = ('linear', 'context', 'menu')
DRAWS = 4000


@dataclass
class Fold:
    keys: np.ndarray
    sizes: np.ndarray
    actor: np.ndarray
    terminal: np.ndarray
    # For every fit game g and candidate direction w, w.T @ metric[g] @ w
    # is the sum of squared displacements on independent policy draws.
    metric: np.ndarray


def feature(data, ids, arm):
    require(arm in ARMS, 'Unknown readout')
    # The gradient at zero residual uses centered moves. The multiplying
    # vector is common to *all* legal moves and never depends on the pick.
    scale = 1. if arm == 'linear' else data['mean' if arm == 'menu' else arm][ids]
    return tuple(np.asarray(data[k][ids], float)*scale for k in ('chosen', 'draw'))


def reduce_lane(data, seat, arm):
    ids = np.flatnonzero(data['seat'] == seat)
    ids = ids[np.argsort(data['game'][ids], kind='stable')]
    keys, sizes = np.unique(data['game'][ids], return_counts=True)
    require(len(keys) > 1 and (data['count'][ids] > 1).all(), 'Need voluntary choices in complete games')
    chosen, draw = feature(data, ids, arm)
    actor, terminal, metric = [], [], []
    for ix in np.split(np.arange(len(ids)), sizes.cumsum()[:-1]):
        rows = ids[ix]
        value = data['v'][rows].astype(float)
        z = data['z'][rows[0]]
        require(z in (-1, 1) and (data['z'][rows] == z).all() and (abs(value) <= 1).all(),
                'Bad game or mixed outcomes')
        actor.append(advantage(value, z) @ chosen[ix])
        terminal.append((z-value) @ chosen[ix])
        metric.append(draw[ix].T @ draw[ix])
    return Fold(keys, sizes, np.stack(actor), np.stack(terminal), np.stack(metric))


def fitted(train, weights):
    """Share counts within a registration, including the independent score draws."""
    keys = train[0].keys
    require(all(np.array_equal(g.keys, keys) for g in train) and weights.shape[1] == len(keys),
            'Registration mismatch')
    gradients = sum(g.actor for g in train)
    direction = weights @ gradients
    # Project once into the span of the per-registration gradients. Keep
    # each game's metric separate, so resampling also refits the RMS scale.
    metric = gradients @ sum(g.metric for g in train) @ gradients.T
    second = np.einsum('bi,bij,bj->b', weights,
                       (weights @ metric.reshape(len(keys), -1)).reshape(-1, len(keys), len(keys)),
                       weights)
    n = weights @ sum(g.sizes for g in train)
    require((second > 0).all() and np.isfinite(second).all() and (n > 0).all(), 'Degenerate readout')
    return direction/np.sqrt(second/n)[:, None]


def evaluate(lanes, weights):
    require(len(lanes) == len(weights) == 2 and len(lanes[0]) == len(lanes[1]) > 0
            and not np.intersect1d(lanes[0][0].keys, lanes[1][0].keys).size, 'Overlapping folds')
    result = {}
    for target in ('terminal', 'actor'):
        result[target] = []
    sizes = []
    for i, test in enumerate(lanes):
        direction = fitted(lanes[1-i], weights[1-i])
        counts = np.stack([weights[i] @ g.sizes for g in test])
        sizes.append(counts)
        for target, output in result.items():
            output.append(np.stack([np.einsum('bw,bw->b', direction, weights[i] @ getattr(g, target))
                                    for g in test]))
    sizes = np.stack(sizes)
    return sizes, {k: 1000*np.stack(v) for k, v in result.items()}


def summarize(scores, sizes):
    def contrast(a, b=None):
        x = scores[a] if b is None else scores[a]-scores[b]
        pooled = x.sum(axis=(0, 1))/sizes.sum(axis=(0, 1))
        return dict(mean=float(pooled[0]), paired95=np.quantile(pooled[1:], [.025, .975]).tolist(),
                    test_lanes=(x[:, :, 0].sum(1)/sizes[:, :, 0].sum(1)).tolist(),
                    test_jobs=(x[:, :, 0].sum(0)/sizes[:, :, 0].sum(0)).tolist())
    return {**{k: contrast(k) for k in ARMS},
            **{'menu_minus_'+k: contrast('menu', k) for k in ('linear', 'context')}}


def report():
    tables = [reply.read(job, reply.DEST/(job+'.npz'), pin)[0] for job, pin in PINS.items()]
    rng = np.random.default_rng(752)
    weights = []
    for i in (0, 1):
        n = len(reply.games(i))
        weights.append(np.vstack([np.ones(n), rng.multinomial(n, np.full(n, 1/n), size=DRAWS)]))
    result = dict(pins=PINS, draws=DRAWS, seed=752, games=sum(len(w[0])*len(tables) for w in weights))
    for seat, name in enumerate(reply.SIDES):
        sizes = None
        scores = {}
        for arm in ARMS:
            groups = [[reduce_lane(data[i], seat, arm) for data in tables] for i in (0, 1)]
            count, scores[arm] = evaluate(groups, weights)
            require(sizes is None or np.array_equal(count, sizes), 'Different score populations')
            sizes = count
            del groups
        result[name] = dict(choices=int(sizes[:, :, 0].sum()),
                            **{target: summarize({arm: scores[arm][target] for arm in ARMS}, sizes)
                               for target in ('terminal', 'actor')})
    return result


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
