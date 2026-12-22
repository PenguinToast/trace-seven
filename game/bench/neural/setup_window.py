"""E1430. Transfer the E1429 update throughout a whole turn or two.

From operator game/ run setup_window.py with one BLAS thread, CUDA hidden.
Reweight archived random number intervals, not logged GPU action indices.
No forecast at the end of a window replaces the final game outcome.
"""
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import setup_direction as setup

study = setup.study
STARTS = range(1, 7)
NAMES = ('first', 'later', 'turn', 'next', 'both')
DIRECTIONS = ('gae', 'one', 'two', 'terminal')


def integrate(turn, ratio, residual, start):
    """Paired difference in win probability for each intervention.

    W_before*(r-1) has conditional mean zero, so subtract a predictable
    baseline separately at each menu. An empty window has unit likelihood.
    """
    require(turn.ndim == 1 and ratio.ndim == 2 and len(ratio) == len(turn) == len(residual)
            and (np.diff(turn) >= 0).all() and (ratio > 0).all(), 'Invalid history')
    result = np.zeros((ratio.shape[1], len(NAMES)))
    weight = np.ones_like(result)
    prior = False
    for i in np.flatnonzero((turn == start) | (turn == start+1)):
        now = turn[i] == start
        mask = np.array([now and not prior, now and prior, now, not now, True])
        delta = weight[:, mask]*(ratio[i, :, None]-1)
        result[:, mask] += delta*residual[i]
        weight[:, mask] += delta
        prior = True
    return result, weight


def likelihood(p, x, interval, moves):
    require(p.ndim == 1 and p.sum() == 1. and (p >= 0).all()
            and 0 <= interval < len(p) and p[interval] > 0, 'Bad uniform partition')
    scores = moves@x.T
    shift = scores-scores[:, interval:interval+1]
    return 1/(np.exp(shift)@p)


def measure(folder, slot, menus):
    moves, _ = setup.prefix(folder, slot, menus)
    require(setup.LABELS == DIRECTIONS and setup.PHASES[-1] == 'whole', 'Wrong update')
    raw = study.fork_control.paired.visible.checked(
        folder/f'plan-features-e1232-{slot}.npz', setup.plan_fit.PINS[slot])
    with np.load(BytesIO(raw), allow_pickle=False) as archive:
        d = {k: archive[k] for k in archive}
    off = np.r_[0, d['n'].cumsum()]
    output = np.empty((len(study.HELD), len(STARTS), 2, len(DIRECTIONS), len(NAMES)))
    rows = different = 0
    for j, i in enumerate(study.HELD):
        idx = np.flatnonzero((d['game'] == i) & (d['turn'] <= max(STARTS)+1))
        ratios = np.ones((len(idx), len(DIRECTIONS)))
        for t, k in enumerate(idx):
            menu = slice(off[k], off[k+1])
            ratios[t] = likelihood(d['mass'][menu].astype(float), d['feature'][menu].astype(float),
                                   d['selected'][k], moves[-1])
            rows += 1
            different += int(d['selected'][k] != d['logged'][k])
        for start in STARTS:
            output[j, start-1] = integrate(d['turn'][idx], ratios,
                                           d['terminal'][idx].astype(float)/2, start)
    return output, rows, different


def report(folder):
    studies = [measure(folder, slot, m) for slot, m in enumerate(study.sustain(folder))]
    require(len(studies) == 4, 'Incomplete field')
    data = np.stack([r[0] for r in studies])
    require(np.isfinite(data).all(), 'Nonfinite estimate')
    effects, weight = data[:, :, :, 0].mean(2)*100, data[:, :, :, 1]
    n = len(study.HELD)
    bootstrap = np.random.default_rng(1430).multinomial(n, np.full(n, 1/n), 10000)

    def estimate(scores):
        require(scores.shape == (4, n), 'Unmatched registrations')
        y = scores.mean(0)
        loo = (y.sum()-y)/(n-1)
        return dict(pp=float(y.mean()), paired95=np.quantile(bootstrap@y/n, [.025,.975]).tolist(),
                    learners=scores.mean(1).tolist(), omit=[float(loo.min()), float(loo.max())])

    scores = {}
    for k, label in enumerate(DIRECTIONS):
        field = dict(zip(NAMES, effects[:, :, k].transpose(2, 0, 1), strict=True))
        field['within'] = field['turn']-field['first']-field['later']
        field['across'] = field['both']-field['turn']-field['next']
        scores[label] = {phase: estimate(x) for phase, x in field.items()}
    scores['two_minus_gae'] = {name: estimate(effects[:, :, 2, j]-effects[:, :, 0, j])
                               for j, name in enumerate(NAMES)}
    avg = weight.mean((0, 1, 2))
    return dict(rows=sum(r[1] for r in studies), different=sum(r[2] for r in studies),
                min_weight=float(weight.min()), max_weight=float(weight.max()),
                avg_range=[float(avg.min()), float(avg.max())], scores=scores)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve(strict=True)), sort_keys=True, allow_nan=False))
