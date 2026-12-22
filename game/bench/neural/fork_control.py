"""E1336. Estimate the full-menu policy gradient from two continuations.

Run from operator game/ with E1326 and E1238 proof files and one
BLAS thread. Use the logged favorite and the randomized challenger.
All proposals keep every alternative with positive probability.
"""
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import draw_adjustment as draws

paired = draws.paired
MODES = ('ordinary', 'stratified', 'difference')
DRAWS = ('original', 'race')


def proposal(scores, actions):
    require(scores.ndim == 1 and len(scores) > 1 and np.isfinite(scores).all(), 'Invalid logits')
    order = np.argsort(-scores, kind='stable')
    a, b = actions
    require(a == order[0] and 0 <= b < len(scores) and a != b, 'Wrong fork')
    p = np.exp(scores.astype(float)-scores[a])
    p /= p.sum()
    u = .5/(len(scores)-1)+.5*int(b == order[1])
    v = p[b]/p[order[1:]].sum()
    require((p > 0).all() and 0 < u <= 1 and 0 < v <= 1, 'Missing proposal support')
    return p, u, v


def estimators(p, actions, v, features, returns):
    """Conditional on B. Last two axes of returns are action (A,B), horizon.

    Ordinary includes the conditional probability masses to integrate
    the single-action draw. Its two summands must be squared separately.
    """
    a, b = actions
    x, z = features[actions]-p@features
    y, w = returns[..., 0, :, None], returns[..., 1, :, None]
    first, other = x*y, z*w
    return first, other, p[a]*first+(p[b]/v)*other, (p[b]/v)*z*(w-y)


def energy(p, actions, u, v, features, returns):
    """Integrate over a target proposal v using the original draw from u."""
    a, b = actions
    x, y, joint, diff = estimators(p, actions, v, features, returns)
    original = (p[a]*x**2+(p[b]/u)*y**2).sum(-1)
    return np.stack((original, (v/u)*(joint**2).sum(-1), (v/u)*(diff**2).sum(-1)), axis=-1)


def arrays(folder):
    index, _, active, contrast, scores, _, _ = paired.load(folder, draws.PINS)
    require(scores.shape == (5, 1720, 2, 3) and active.sum() == 1675, 'Wrong cohort')
    # root, logit/readout, actual/projected proposal, draw, horizon, estimator
    data = np.zeros((len(index), 2, 2, 5, 3, 3))
    weights = np.zeros(len(index))
    for slot in range(4):
        path, pins, roots = paired.visible.source(folder, slot)
        raw = paired.visible.checked(path/'features.npy', pins['features.npy'])
        z = np.load(BytesIO(raw), allow_pickle=False).astype(float)
        offset = 0
        for i, root in enumerate(roots):
            j = slot*430+i
            require(bool(root) == bool(active[j]), 'Changed root mask')
            if not root:
                continue
            moves = root['actions']
            p, u, v = proposal(np.asarray(root['scores']), moves)
            weights[j] = v/u
            options = z[offset:offset+len(p)]
            offset += len(p)
            require(np.array_equal(options[moves[0]]-options[moves[1]], contrast[j]),
                    'Wrong policy feature order')
            y = scores[:, j]-(root['value']+1)/2
            for k, feat in enumerate((np.eye(len(p)), options)):
                for m, prop in enumerate((u, v)):
                    data[j, k, m] = energy(p, moves, u, prop, feat, y)
        require(offset == len(z), 'Unused actions')
    return index, active, weights, data


def summarize(index, data):
    require(data.shape == (len(index), 3) and np.isfinite(data).all() and np.min(data) >= 0,
            'Invalid second moments')
    sums = np.zeros((430, 3))
    np.add.at(sums, index, data)
    mult = np.random.default_rng(1336).multinomial(430, np.full(430, 1/430), 10000)
    pooled = np.vstack((sums.sum(0), mult@sums))
    require((pooled[:, 0] > 0).all(), 'Empty benchmark')
    ratios = 2*pooled[:, 1:]/pooled[:, :1]
    omitted = sums.sum(0)-sums
    require((omitted[:, 0] > 0).all(), 'Insufficient independent deals')
    loo = 2*omitted[:, 1:]/omitted[:, :1]
    by_policy = data.reshape(4, 430, 3).sum(1)
    return dict(ordinary=float(data[:, 0].mean()),
                **{name: dict(ratio=float(ratios[0, k]),
                              interval=np.quantile(ratios[1:, k], [.025, .975]).tolist(),
                              omit=[float(loo[:, k].min()), float(loo[:, k].max())],
                              learners=(2*by_policy[:, k+1]/by_policy[:, 0]).tolist())
                   for k, name in enumerate(MODES[1:])})


def report(folder):
    index, active, weights, data = arrays(folder)
    result = {}
    for j, layer in enumerate(('logits', 'readout')):
        for k, target in enumerate(('actual', 'projected')):
            for method, subset in zip(DRAWS, (slice(3), slice(3, 5)), strict=True):
                mean = data[:, j, k, subset].mean(1)
                result[f'{layer}_{target}_{method}'] = {
                    h: summarize(index, mean[:, i]) for i, h in enumerate(draws.NAMES)}
    w = weights[active]
    return dict(active=int(active.sum()), weight_mean=float(w.mean()), weight_max=float(w.max()),
                ess=float(w.sum()**2/(w@w)), results=result)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), allow_nan=False, sort_keys=True))
