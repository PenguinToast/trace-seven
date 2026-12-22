"""E1439. Test what the learned second round actually forecasts.

From operator game/ in E1436's environment run successor_gap.py.
Return to raw win units before testing against the five played paired
continuations. No change of policy or forecast scale selected by scoring.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import successor_credit as base


def contrasts(predicted, labels):
    """Score the second-round change separately from accumulated levels."""
    one, two, end = labels.T
    require(predicted.shape == (len(labels), len(base.NAMES)) and labels.shape == (len(labels), 3)
            and np.isfinite(predicted).all() and np.isfinite(labels).all(), 'Invalid forecasts')
    p = dict(zip(base.NAMES, predicted.T, strict=True))
    # E1436 reports changes in signed value. Convert to probabilities.
    a, b = p['model1']/2, p['model2']/2
    first, second = p['direct1']/2, p['direct2']/2
    yield 'one', one, a
    yield 'two', two, b
    yield 'direct_two', two, second
    yield 'shuffled_two', two, p['shuffle2']/2
    yield 'second_round', two-one, b-a
    yield 'direct_second_round', two-one, second-first
    yield 'terminal', end, b
    yield 'direct_terminal', end, second
    # Does extending the prediction improve on stopping at the first round?
    yield 'extend_to_two', two-a, b-a
    yield 'extend_to_terminal', end-a, b-a


def evaluate(predicted, targets, active, held):
    n = len(range(held, base.N, 3))
    require(active.shape == (4*n,) and active.dtype == bool and targets.shape == (5, 4*n, 3)
            and not predicted[~active].any(), 'Incomplete registration groups')
    counts = np.random.default_rng([1439, held]).multinomial(n, np.full(n, 1/n), 10000)
    den = counts@active.reshape(4, n).sum(0)
    require((den > 0).all(), 'Empty resample')
    result = {}
    for key, y, x in contrasts(predicted, targets.mean(0)):
        # Gain in squared probability error relative to zero. Averaging
        # labels first has the exact same paired difference as averaging
        # the five squared-error differences separately.
        gain = (2*y*x-x*x)*10000
        points = (gain*active).reshape(4, n)
        interval = np.quantile(counts@points.sum(0)/den, [.025, .975])
        result[key] = dict(active=int(active.sum()), gain=float(gain[active].mean()),
                           paired95=interval.tolist(), rms_pp=float(100*np.sqrt(np.mean(x[active]**2))),
                           by_learner=(points.sum(1)/active.reshape(4, n).sum(1)).tolist())
    return result


def report(folder):
    data = base.inputs(folder)
    fits = []
    for held in range(3):
        ws = []
        for slot in range(4):
            directions, info = base.fit(data, slot, held)
            ws.append(np.stack([directions[k] for k in base.NAMES])*np.array(info['rms'])[:, None]/.1)
        fits.append(np.stack(ws))
    panel = base.draw_adjustment
    index, lane, active, x, scores, _, _ = panel.paired.load(folder, panel.PINS)
    require(scores.shape == (5, base.N*4, 2, 3) and np.isin(scores[..., 2], [0, 1]).all(),
            'Incomplete continuation labels')
    reports = []
    for held, ws in enumerate(fits):
        take = index%3 == held
        predicted = np.einsum('nj,nkj->nk', x[take], ws[lane[take]])
        delta = scores[:, take, 0]-scores[:, take, 1]
        reports.append(evaluate(predicted, delta, active[take], held))
    return reports


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve(strict=True)), sort_keys=True, allow_nan=False))
