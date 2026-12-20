"""E745. Measure action sampling noise and credit on E581's paired outcomes.

Use the full pinned, previously checked branch files. Estimate the binary
gradient error *difference* using a separate pair of policy continuations.
No simulator, checkpoint, training weights or evaluation games are needed.
"""
from pathlib import Path
import sys
import json

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_report as forks
from stream_fixture import require, checked


ROOT = Path('.neural/paired-e581')
PIN = 'd48830070cd338cabdfb0d2c94fd02e49897683dd86b3c07c3d54403d82f065f'


def records():
    manifest = forks.manifest(ROOT, PIN)

    def read(name):
        return json.loads(checked(ROOT/name, manifest['hashes'][name]))

    for lane in (0, 1):
        pairs = read(f'deals-{lane}.json')['pairs']
        branches = []
        for d, m in forks.BRANCHES:
            key = f'{lane}-{d}-{m}'
            branch, audit = read(key+'.json'), read(key+'.audit.json')
            require((branch['lane'], branch['draw'], branch['move']) == (lane, d, m)
                    and len(branch['roots']) == len(audit) == len(pairs) == manifest['games'],
                    'Incomplete paired continuations')
            branches.append((branch['roots'], audit))
        for i, pair in enumerate(pairs):
            roots = [root[i] for root, _ in branches]
            if all(r is None for r in roots):
                continue
            first = roots[0]
            require(all(r is not None and all(r[k] == first[k] for k in forks.ROOT_KEYS)
                        and abs(r['p']-first['p']) < 1e-6 and abs(r['v']-first['v']) < 1e-6
                        for r in roots), 'Different starting decision')
            registration = tuple((d['identity'], tuple(sorted(d['cards'].items()))) for d in pair)
            z = [1. if audit[i]['winner'] == first['seat'] else -1. for _, audit in branches]
            yield registration, first['seat'], first['p'], first['v'], [r['future'] for r in roots], z


def targets(future, outcome, tail=.8):
    """Expected actor targets, ordinary and delayed, in units of signed result.

    Bootstrap from the last stored voluntary value if the 32-row tape fills
    up. No future outcomes are substituted for censored value predictions.
    """
    require(len(future) <= 32 and 0 < tail < 1 and outcome in (-1., 1.)
            and all(-1 <= v <= 1 for v in future), 'Invalid voluntary tape')
    base = later = future[-1] if len(future) == 32 else outcome
    for v in reversed(future):
        later, base = base, (1-tail)*v + tail*base
    return base, later


def parts(p, advantage, result):
    """Arrays shaped [deal, draw, move]. Integrate over the original move coin.

    A signed action score is 1-p or -p. Multiplying the *other* draw's
    terminal contrast by p(1-p) gives a second estimate of the gradient.
    Constant squared target terms drop from paired excess risks.
    """
    require(advantage.shape == result.shape == (len(p), 2, 2) and ((0 <= p) & (p <= 1)).all(),
            'Need both actions under each draw')
    p = p[:, None]
    w = p * (1-p)
    minus, plus = -p*advantage[:, :, 0], (1-p)*advantage[:, :, 1]
    mean = (1-p)*minus + p*plus
    energy = (1-p)*minus**2 + p*plus**2
    truth = w*(result[:, :, 1]-result[:, :, 0])
    sampling = w*(plus-minus)**2
    require(np.allclose(energy, sampling + mean**2, atol=1e-13), 'Mixture accounting')
    return dict(energy=energy.mean(1), sampling=sampling.mean(1),
                continuation=.5*(mean[:, 0]-mean[:, 1])**2,
                repeat=mean[:, 0]*mean[:, 1],
                excess=(energy - 2*mean*truth[:, ::-1]).mean(1),
                persistent=w[:, 0]*(plus-minus).prod(axis=1))


def score(rows):
    ids = {}
    cluster = np.asarray([ids.setdefault(key, len(ids)) for key, *_ in rows])
    p = np.array([r[2] for r in rows])
    v = np.array([r[3] for r in rows])[:, None, None]
    z = np.array([r[5] for r in rows]).reshape(-1, 2, 2)
    base, later = np.array([[targets(f, win) for f, win in zip(future, outcomes, strict=True)]
                            for *_, future, outcomes in rows]).reshape(-1, 2, 2, 2).transpose(3, 0, 1, 2)
    a, b = (parts(p, pred-v, z) for pred in (base, later))
    require(np.allclose(a['energy'], a['sampling']+a['continuation']+a['repeat']), 'Energy identity')
    draws = np.random.default_rng(745).multinomial(len(ids), np.full(len(ids), 1./len(ids)), size=4000)
    weights = draws[:, cluster]
    denominator = weights @ a['energy']
    require(denominator.min() > 0, 'Degenerate bootstrap')

    def pct(x):
        return [100*x.sum()/a['energy'].sum(), *np.quantile(100*(weights@x)/denominator, [.025, .975])]

    return dict(positions=len(rows), groups=len(ids), balanced=int((np.minimum(p, 1-p) >= .1).sum()),
                effective=float(a['energy'].sum()**2/(a['energy']@a['energy'])),
                **{k: pct(a[k]) for k in ('sampling', 'persistent', 'continuation', 'repeat', 'excess')},
                delayed_minus_ordinary=pct(b['excess']-a['excess']))


if __name__ == '__main__':
    rows = list(records())
    for seat in ('corp', 'runner'):
        print(seat, json.dumps(score([r for r in rows if r[1] == seat]), allow_nan=False))
