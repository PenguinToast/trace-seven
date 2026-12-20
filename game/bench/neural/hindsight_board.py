"""E877. Can a menu predict later physical changes? Do they improve paired credit?

CPU, one BLAS thread, previously captured E588 and E877 evidence only.
Compare the policy-selected legal readout with its independently sampled
counterpart. All future fields are loss targets. No new games or actions.
"""
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import hindsight_pair as pilot
import outcome_capture as capture

N = len(capture.FEATURES)
START = 2+len(pilot.HORIZONS)


def changes(a):
    """One game, one seat. Missing endpoint is a separate flag, never another game."""
    inputs = np.arcsinh(a.astype(float))
    diff = np.zeros_like(inputs)
    diff[:-1] = inputs[1:]-inputs[:-1]
    valid = np.ones(len(a))
    valid[-1] = 0
    return np.column_stack((valid, diff))


def predict(train, test):
    """Fit a linear map from policy-centered readout to observed changes.

    A function of the menu alone has zero covariance with such features
    under exact sampling. The independent draw checks that approximation.
    """
    a = train.future[:, START] == 1
    b = test.future[:, START] == 1
    x = train.x[a].astype(float)
    labels = train.future[a, START+1:]
    gram = x.T @ x
    w = np.linalg.solve(gram+np.eye(x.shape[1])*(gram.trace()/len(gram)), x.T @ labels)
    target = test.future[:, START+1:]
    pred = {'zero': np.zeros_like(target), 'chosen': test.x @ w, 'draw': test.y @ w}
    scores = {'rows': pilot.aggregate(test, b.astype(float))}
    for name, mask in [('resources', slice(0, N)), ('board', slice(N, None))]:
        for kind, estimate in pred.items():
            error = (estimate[:, mask]-target[:, mask])**2
            scores[name+'_'+kind] = pilot.aggregate(test, error.sum(1)*b)
    return scores


def summary(samples):
    rng = np.random.default_rng(877)
    results = {}
    for sample in samples:
        n = len(sample['rows'])
        weights = np.vstack([np.ones(n), rng.multinomial(n, [1/n]*n, size=pilot.DRAWS)])
        for key, scores in sample.items():
            results[key] = results.get(key, 0) + weights @ scores
    out = dict(eligible=int(results['rows'][0]))
    for name in ('resources', 'board'):
        base = results[name+'_zero']
        require((base > 0).all(), 'No observed movement')
        errors = {k: results[name+'_'+k] for k in ('draw', 'chosen')}
        out[name] = {}
        for comparison, error in [('zero', base), ('draw', errors['draw'])]:
            gain = 100*(error-errors['chosen'])/base
            out[name][comparison+'_less_chosen_pct_of_zero'] = [gain[0], *np.quantile(gain[1:], [.025, .975])]
    return out


def restrict(sample, board):
    # Always condition on the original E874 path and observation availability.
    # The only difference between arms is the nine physical-board deltas.
    return pilot.Sample(sample.group, sample.x, sample.y,
                        sample.future if board else sample.future[:, :START+1+N])


def report():
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    require(not torch.cuda.is_available(), 'Expected CPU scoring')
    require(not np.intersect1d(pilot.reply.games(0), pilot.reply.games(1)).size, 'Overlapping lanes')
    tables = [pilot.reply.read(job, pilot.reply.DEST/(job+'.npz'), pin)[0] for job, pin in pilot.PINS.items()]
    observed = capture.read()
    require(all(len(source['game']) == len(a) for pair, arrays in zip(tables, observed, strict=True)
                for source, a in zip(pair, arrays, strict=True)), 'Changed E877 coverage')

    def extra(job, lane, ids):
        return changes(observed[job][lane][ids])

    report = dict(pins=pilot.PINS, observation=capture.PIN, forecast_seed=877,
                  posterior_seed=pilot.SEED, draws=pilot.DRAWS)
    for seat, name in enumerate(pilot.reply.SIDES):
        full = [pilot.sample(tables, seat, lane, extra=extra) for lane in (0, 1)]
        prediction = summary([predict(full[1-i], full[i]) for i in (0, 1)])
        results = {'forecast': prediction}
        for method in ('resources', 'board'):
            data = [restrict(s, method == 'board') for s in full]
            stats = [pilot.readout(data[1-i], data[i], extended=True) for i in (0, 1)]
            if method == 'resources':
                control = stats
            else:
                for a, b in zip(stats, control, strict=True):
                    a['lift_from_board'] = a['path'] - b['path']
            results[method] = pilot.results(stats)
        report[name] = results
    return report


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
