"""E881. Do legal opportunities after a choice identify useful policy axes?

CPU only. Read the four authenticated E588 tables once, with one BLAS
thread and CUDA hidden. No new actions, evaluations or policy updates.
"""
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import hindsight_pair as pilot


RANK = 16
SEED = 881
HORIZONS = {'next': (1,), 'four': (1, 2, 3, 4), 'later': (2, 3, 4)}
KINDS = pilot.reply.KINDS
WIDTH = KINDS+1
PHASES = 17
START = 2+len(pilot.HORIZONS)


def targets(mass, count):
    """One seat and game only. Require all four future menus in every arm."""
    require(mass.shape == (len(count), KINDS) and np.all(count > 1)
            and np.isfinite(mass).all() and np.all(mass >= 0) and np.all(mass[:, 0] == 0)
            and np.allclose(mass.sum(1), 1, atol=1e-10, rtol=0), 'Malformed menu support')
    present = np.column_stack((mass > 0, np.log(count.astype(float))))
    n = max(0, len(count)-4)
    columns = [np.arange(len(count)) < n, present]
    for horizons in HORIZONS.values():
        delta = np.zeros_like(present)
        weights = .8**np.arange(len(horizons))
        for h, weight in zip(horizons, weights/weights.sum(), strict=True):
            delta[:n] += weight * (present[h:h+n]-present[:n])
        columns.append(delta)
    return np.column_stack(columns)


def dataset(tables, seat, lane):
    def extra(job, fold, ids):
        data = tables[job][fold]
        phase = data['phase'][ids]
        require(np.all((0 < phase) & (phase < PHASES)), 'Unknown phase')
        return np.column_stack((targets(data['mass'][ids], data['count'][ids]),
                                np.eye(PHASES)[phase], data['context'][ids]))
    return pilot.sample(tables, seat, lane, extra=extra)


def split(sample):
    u = sample.future[:, START:]
    keep = u[:, 0] == 1
    end = 1+WIDTH*(1+len(HORIZONS))
    context = np.column_stack((u[keep, 1:1+WIDTH], u[keep, end:]))
    return keep, context, u[keep, 1+WIDTH:end]


def baseline(train, test, targets):
    """Ridge on current legal kinds, log count, phase and recurrent context."""
    mu = train.mean(axis=0)
    scale = train.std(axis=0).clip(min=1e-4)
    x = (train-mu)/scale
    center = targets.mean(axis=0)
    w = np.linalg.solve(x.T@x + .01*len(x)*np.eye(x.shape[1]), x.T@(targets-center))
    return center + x@w, center + ((test-mu)/scale)@w


def projection(matrix, rank=RANK):
    axes, scale, _ = np.linalg.svd(matrix, full_matrices=False)
    require(0 < rank <= len(scale) and scale[rank-1] > 1e-10, 'Insufficient feature rank')
    return axes[:, :rank] @ axes[:, :rank].T


def unit(vector, draws):
    rms = np.sqrt(np.mean((draws@vector)**2))
    require(np.isfinite(rms) and rms > 0, 'Degenerate direction')
    return vector/rms


def evaluate(train, test):
    a, x, y = split(train)
    b, xt, yt = split(test)
    fit, control = baseline(x, xt, y)
    actions = train.x[a].astype(float)
    gram = actions.T@actions
    # One mean eigenvalue of ridge, as in E877. Hold out registration
    # indices for every fitted object including axes and normalizers.
    w = np.linalg.solve(gram+np.eye(len(gram))*gram.trace()/len(gram), actions.T@(y-fit))
    offsets = {'current': np.zeros_like(control), 'played': test.x[b]@w, 'spare': test.y[b]@w}
    stats = {'complete': pilot.aggregate(test, b.astype(float)),
             'menus': pilot.aggregate(test, np.ones(len(b)))}
    gradient = train.future[:, 0]@train.x
    vectors = {'ordinary': gradient, 'pca': projection(gram)@gradient}
    for j, name in enumerate(HORIZONS):
        first = WIDTH*j
        modes = slice(first, first+KINDS)
        # Only kind changes contribute axes. Menu size is a separate diagnostic.
        vectors[name] = projection(w[:, modes])@gradient
        for feature, select in (('kinds', modes), ('width', slice(first+KINDS, first+WIDTH))):
            for arm, offset in offsets.items():
                error = yt[:, select]-control[:, select]-offset[:, select]
                stats[f'{name}_{feature}_{arm}'] = np.bincount(
                    test.group[b], weights=np.sum(error**2, axis=1), minlength=54)
    for arm, vector in vectors.items():
        shift = test.x@unit(vector, train.y)
        for j, outcome in enumerate(('gae', 'terminal')):
            stats[f'{arm}_{outcome}'] = pilot.aggregate(test, shift * test.future[:, j])
    return stats


def estimates(stats):
    out = {}
    for name in HORIZONS:
        for feature in ('kinds', 'width'):
            root = name+'_'+feature+'_'
            base = stats[root+'current']
            require(np.all(base > 0), 'Missing movement')
            for comparison in ('current', 'spare'):
                out[root+'vs_'+comparison] = 100*(stats[root+comparison]-stats[root+'played'])/base
    for outcome in ('gae', 'terminal'):
        for name in ('ordinary', 'pca', *HORIZONS):
            k = name+'_'+outcome
            out[k] = 1000*stats[k]/stats['menus']
            if name in HORIZONS:
                for ref in ('ordinary', 'pca'):
                    out[k+'_vs_'+ref] = out[k]-out[ref+'_'+outcome]
    return out


def paired(lanes):
    rng = np.random.default_rng(SEED)
    values = {}
    for sample in lanes:
        n = len(sample['menus'])
        require(n == 54, 'Expected 54 matched registrations per lane')
        weights = np.vstack([np.ones(n), rng.multinomial(n, [1/n]*n, size=pilot.DRAWS)])
        for k, scores in sample.items():
            values[k] = values.get(k, 0) + weights@scores
    intervals = {k: [v[0], *np.quantile(v[1:], [.025, .975])] for k, v in estimates(values).items()}
    return dict(menus=int(values['menus'][0]), complete=int(values['complete'][0]), estimates=intervals,
                folds=[estimates({k: v.sum() for k, v in sample.items()}) for sample in lanes])


def report():
    require(not torch.cuda.is_available(), 'Expected CPU pilot')
    require(not np.intersect1d(pilot.reply.games(0), pilot.reply.games(1)).size, 'Overlapping lanes')
    tables = [pilot.reply.read(job, pilot.reply.DEST/(job+'.npz'), pin)[0] for job, pin in pilot.PINS.items()]
    out = dict(pins=pilot.PINS, seed=SEED, draws=pilot.DRAWS, rank=RANK, horizons=HORIZONS)
    for seat, name in enumerate(pilot.reply.SIDES):
        samples = [dataset(tables, seat, lane) for lane in (0, 1)]
        out[name] = paired([evaluate(samples[1-i], samples[i]) for i in (0, 1)])
        del samples
    return out


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
