"""E1217. Project a fresh policy update onto a fixed pair of actions.

Perturb the two logits by -q and 1-q respectively, q=p1/(p0+p1).
The direction already has zero mean under the full action distribution.
All other choices have zero score along this direction. The pair from
earlier play is fixed before integrating over a NEW categorical sample.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from turn_credit_study import FIELD, METHODS, N, load, other, require, returns


def moments(probability, baseline, outcomes, targets):
    """One fixed root. targets[future, action, rule] and outcomes[future, action]."""
    p = np.array(probability, dtype=np.float64)
    require(p.shape == (2,) and (p >= 0).all() and 0 < p.sum() <= 1.000001 and -1 <= baseline <= 1
            and outcomes.shape == (3, 2) and np.isin(outcomes, (-1.,1.)).all()
            and targets.ndim == 3 and targets.shape[:2] == (3,2) and (np.abs(targets) <= 1).all(),
            'Bad branch score inputs')
    # A few ulps of excess are possible when the two actions exhaust the menu.
    p /= max(1., p.sum())
    s = p.sum()
    q = p[1]/s
    direction = np.array([-q, 1-q])
    g = (targets-baseline)*direction[None,:,None]
    mean = (g*p[None,:,None]).sum(1).T
    energy = (g*g*p[None,:,None]).sum(1).T
    truth = (outcomes*(p*direction)).sum(1)
    # Across moves, then across continuation streams at a fixed real deal.
    sampling = (energy-mean**2).mean(1)
    continuation = (mean*(mean-other(mean))).mean(1)
    repeated = (mean*other(mean)).mean(1)
    norm = energy.mean(1)
    alignment = (mean*other(truth)).mean(1)
    require(np.allclose(norm, sampling+continuation+repeated, atol=1.e-12)
            and (sampling > -1.e-12).all(), 'Sampling decomposition failed')
    return dict(energy=norm, sampling=sampling, continuation=continuation, repeat=repeated,
                alignment=alignment, risk=norm-2*alignment, paired_risk=norm-sampling-2*alignment,
                persistent_risk=repeated-2*alignment)


def inputs(rows):
    root = rows[0]['root']
    outcomes = np.empty((3,2))
    targets = np.empty((3,2,len(METHODS)))
    for r, row in enumerate(rows):
        for k, move in enumerate(root['moves']):
            key = str(move)
            z = 1. if row['actual'][key]['winner'] == 'runner' else -1.
            outcomes[r,k] = z
            t, shifts = returns(row['tapes'][key], row['turn'], z)
            targets[r,k,:-1] = t[list(shifts)]
            targets[r,k,-1] = .8*targets[r,k,0]+.2*targets[r,k,3]
    return root['probs'], root['value'], outcomes, targets


def unpack(rows):
    return moments(*inputs(rows))


def panel(data):
    """Bootstrap complete registrations. A missing opportunity contributes zero."""
    n = len(data)
    ids = [r['index'] for r,_ in data]
    require(np.array_equal(np.bincount(ids), np.full(N, n//N)), 'Incomplete panel')
    roots = [(r['index'], r['root'], items) for r,items in data if r['root']]
    totals = {name: np.zeros((N, len(METHODS))) for name in roots[0][2]}
    for i, _, terms in roots:
        for name, row in terms.items():
            totals[name][i] += row
    energy = totals['energy'][:,0]
    w = np.random.default_rng(1217).multinomial(N, np.full(N, 1./N), 10000)
    den = w@energy
    require(den.min() > 0, 'No variation in policy gradient')
    def interval(x):
        return dict(mean=float(100*x.sum()/energy.sum()),
                    interval95=np.quantile(100*(w@x)/den,[.025,.975]).tolist())
    effects = {}
    for j, method in enumerate(METHODS):
        effects[method] = {name: interval(vals[:,j]) for name, vals in totals.items()}
        if j:
            for name in ('risk', 'paired_risk', 'persistent_risk', 'sampling', 'continuation', 'alignment'):
                a = totals[name]
                effects[method][name+'_change'] = interval(a[:,j]-a[:,0])
    return dict(games=n, roots=len(roots),
                balanced=sum(min(r['probs']) >= .1 for _,r,_ in roots),
                support=float(np.mean([sum(r['probs']) for _,r,_ in roots])),
                effective_pairs=float(energy.sum()**2/(energy@energy)),
                reference_energy=float(energy.sum()/n), effects=effects)


def report(directory):
    pins, all_data = {}, []
    for grid in 'ab':
        trios, pins[grid] = load(directory, grid)
        all_data.extend((grid, trio[0], unpack(trio) if trio[0]['root'] else None) for trio in trios)
    subsets = [('all', 'ab', FIELD), ('transfer', 'ab', FIELD[:2]), *((f, 'ab', [f]) for f in FIELD),
               ('a', 'a', FIELD), ('b', 'b', FIELD)]
    return dict(receipts=pins, units='percentage of ordinary projected actor energy',
                panels={key: panel([(r, x) for g, r, x in all_data if g in grids and r['corp'] in foes])
                        for key, grids, foes in subsets})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    print(json.dumps(report(cli.parse_args().directory), allow_nan=False, sort_keys=True))
