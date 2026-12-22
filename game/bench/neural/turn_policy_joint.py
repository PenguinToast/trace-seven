"""E1460. Does the opening change how two later Runner choices depend on each other?

Run on the five E1326 paired continuations from operator game/. All future
choices, including absence at a boundary, are retrospective labels only.
"""
from itertools import combinations
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import draw_adjustment as panel
import plan_order
from turn_policy_targets import VOCAB, N


def endpoints(events, size=N):
    """Two subsequent mains, and the last main before the next turn vs its first."""
    # Index zero denotes absence. Always keep skipped decisions and early game ends.
    require(events.ndim == 2 and events.shape[1] == 6 and np.isin(events[:, 5], VOCAB).all(),
            'Unexpected main events')
    out = np.zeros((size, 2, 2, 2), dtype=int)
    lengths = np.zeros((size, 2, 2), dtype=int)
    for i, arm, turn, ordinal, _, kind in events.tolist():
        require(0 <= i < size and arm in (0, 1) and turn in (0, 1)
                and ordinal == lengths[i, arm, turn], 'Unexpected sequence')
        code = np.searchsorted(VOCAB, kind)+1
        lengths[i, arm, turn] += 1
        if turn == 0:
            if ordinal < 2:
                out[i, arm, 0, ordinal] = code
            out[i, arm, 1, 0] = code
        elif ordinal == 0:
            out[i, arm, 1, 1] = code
    return out


def covariance(x, y, j, k):
    """One independent pair estimates P(X,Y) minus P(X)P(Y) for each arm."""
    return .5*(x[j]-x[k])[..., :, None]*(y[j]-y[k])[..., None, :]


def score_terms(codes):
    """Use disjoint pairs for every squared covariance, never a self-product."""
    require(codes.ndim == 4 and len(codes) == 5 and codes.shape[2:] == (2, 2)
            and ((codes >= 0) & (codes <= len(VOCAB))).all(), 'Expected five paired draws')
    x, y = np.eye(1+len(VOCAB))[codes].transpose(3, 0, 1, 2, 4)
    pairs = list(combinations(range(5), 2))
    terms = np.stack([covariance(x, y, *p) for p in pairs])
    require(not terms.sum(-1).any() and not terms.sum(-2).any(), 'Marginal effects in covariance')
    changes = terms[:, :, 0]-terms[:, :, 1]
    joint = x[..., :, None]*y[..., None, :]
    joint = joint[:, :, 0]-joint[:, :, 1]
    first, second = zip(*[(a, b) for a, b in combinations(range(len(pairs)), 2)
                           if set(pairs[a]).isdisjoint(pairs[b])], strict=True)
    require(len(first) == 15, 'Missing independent draws')
    def repeat(z):
        return np.mean([(z[a]*z[b]).sum((-1, -2)) for a, b in zip(first, second, strict=True)], axis=0)
    total = ((joint.sum(0)**2-(joint**2).sum(0)).sum((-1, -2)))/20
    return np.stack((joint.mean(0), changes.mean(0)), 1), np.column_stack((
        total, repeat(terms).mean(1), repeat(changes), repeat(changes[..., 1:, 1:])))


def inputs(folder):
    events, rows, kinds = [], [], []
    paired = panel.paired
    for slot in range(4):
        sample = paired.original.sample(folder, slot, paired.visible.PINS[slot])
        active = np.array([r[3] for r in sample])
        rows.extend(r for r in sample if r[3])
        group = []
        for _, _, _, _, observation in paired.sources(folder, slot, panel.PINS[slot::4]):
            require(np.array_equal(active, observation['active']), 'Wrong paired openings')
            if not group:
                kinds.append(observation['kinds'][active])
            group.append(endpoints(observation['events'])[active])
        events.append(np.stack(group))
    index, slot, _, _, _, _, features, _ = map(np.asarray, zip(*rows, strict=True))
    require(features.shape == (1675, 192) and len(np.unique(slot*N+index)) == len(rows),
            'Missing or duplicate roots')
    return index, features, plan_order.original.contrast(np.concatenate(kinds), 128), np.concatenate(events, 1)


def report(folder):
    index, x, kinds, events = inputs(folder)
    require(events.shape == (5, len(index), 2, 2, 2), 'Missing continuation')
    result = {}
    for j, label in enumerate(('within', 'across')):
        target, terms = score_terms(events[..., j, :])
        detail = {}
        for fold in (None, 0, 1, 2):
            held = np.ones(len(index), dtype=bool) if fold is None else index % 3 == fold
            keys, groups = np.unique(index[held], return_inverse=True)
            n = len(keys)
            sizes = np.bincount(groups)
            draws = np.random.default_rng(1460).multinomial(n, np.full(n, 1/n), 10000)
            denom = draws @ sizes

            def estimate(rows):
                avg = (draws @ np.bincount(groups, weights=rows))/denom
                return [float(rows.mean()), *np.quantile(avg, [.025, .975]).tolist()]

            if fold is None:
                detail['repeat'] = {k: estimate(v) for k, v in zip(
                    ('joint_gap', 'per_arm_cov', 'cov_gap', 'nonempty_cells'), terms.T, strict=True)}
                continue
            baseline, forecast = plan_order.forecasts(x, kinds, target[None], ~held, held)
            def gain(pred):
                return (pred*(2*target[held]-pred)).sum((-1, -2))
            base, full = gain(baseline), gain(forecast)
            detail[str(fold)] = {key: dict(types=estimate(base[:, i]), full=estimate(full[:, i]),
                                           extra=estimate(full[:, i]-base[:, i]))
                                 for i, key in enumerate(('joint', 'cov'))}
        result[label] = detail
    return result


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), allow_nan=False, sort_keys=True))
