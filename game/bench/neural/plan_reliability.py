"""E1496. Does the extra turn help rank contingent plans across sampled worlds?

Run plan_reliability.py .neural in the E1453 CPU environment. Leave one
registration out across policies and deals. Fit on E1219 and E1222 synthetic
forecasts only. E1224 uses a different stream schedule and stays out of all
fitting. This is an exploratory comparison on known development panels.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_screen as screen
import turn_follow_score as follow
from turn_coordination import archived, pool, read, require, _bind, FOES
from turn_scenarios import CURRENT

N = 144
SHUFFLES = 16
JOINT = '2db57fa7df969e21c095f0347554875033785768f2c619cc8ad4c988a1a45467'
SCOPES = dict(transfer=[0, 1], hard=[2], medium=[0], guarded=[1], all=[0, 1, 2])


def fitting(gaps, eligible, held, seed):
    """Equal scenario weight, no intercept. Hold out every row of a registration.

    Axes are study, grid, opponent, registration, horizon and (world, Corp).
    Fit only on Medium and Guarded. Break the extra turn's information by
    permuting its four increments together among matched fitting openings.
    Keep the current scores and their relation to the target intact.
    """
    require(gaps.shape == (2, 2, 3, N, 2, 4) and eligible.shape == gaps.shape[:-2]
            and 0 <= held < N, 'Incomplete study grid')
    mask = eligible[:, :, :2].copy()
    mask[..., held] = False
    i, g, f, reg = np.nonzero(mask)
    z = gaps[i, g, f, reg]
    first, late = z[:, 0], z[:, 1]
    # 00 vs 11, 01 vs 10. Both the hidden world and the Corp draw change.
    target = late[:, ::-1]
    increment = late-first
    # Both source grids alternate public round three and six by index.
    group = ((i*2+g)*2+f)*2+reg%2
    rng = np.random.default_rng(seed)
    order = np.tile(np.arange(len(z)), (1+SHUFFLES, 1))
    for label in range(16):
        ids = np.flatnonzero(group == label)
        require(len(ids) >= 2, 'Empty training stratum')
        for row in order[1:]:
            ring = rng.permutation(ids)
            row[ring] = np.roll(ring, 1)
    require(not (order[1:] == order[:1]).any(), 'Unchanged negative control')
    # Solve the two-column normal equations per permutation. The second
    # regressor has the same sum of squares before and after shuffling.
    x, y = first.ravel(), target.ravel()
    d = increment[order].reshape(len(order), -1)
    xy, xx, dd = x@y, x@x, d[0]@d[0]
    xd = d@x
    det = xx*dd-xd**2
    require((det > 0).all(), 'Degenerate plan scores')
    beta = (xx*(d@y)-xd*xy)/det
    return np.column_stack(((xy-xd*beta)/xx, beta)), len(z)


def policies(gaps, fits):
    """Probabilities of stream one using the original sampled opening.

    Average the four forecasts before choosing. Integrate ties and the
    random assignment of a control fit. Missing forecasts have zero gaps.
    """
    first, late = np.moveaxis(gaps.mean(-1), -1, 0)
    require(first.shape[-1] == len(fits) and np.isfinite(gaps).all(), 'Invalid forecasts')
    estimates = first[..., None]*fits[:, :, 0] + (late-first)[..., None]*fits[:, :, 1]
    def choose(score):
        return .5 + .5*np.sign(score)
    return dict(coin=np.full(first.shape, .5), one=choose(first), two=choose(late),
                learned=choose(estimates[..., 0]), shuffled=choose(estimates[..., 1:]).mean(-1))


def archived_follow(path, grid, evidence):
    """Verify historical identities via pinned manifests, without a live evaluator."""
    columns = {}
    for role in follow.ROLES:
        pin = evidence[grid+role]
        receipt = read(path/f'turn-follow-e1224-{grid}-{role}'/'complete.json', pin['sha256'])
        spec = receipt['spec']
        require(spec['grid'] == grid and spec['role'] == role, 'Wrong follow-up worker')
        # Reuse the original batch hashes, per-deal validator and count checks.
        load = _bind(follow.load, identity=lambda *args: spec)
        columns[role], receipt = load(path, grid, role)
        require(receipt == pin, 'Changed E1224 worker evidence')
    for group in zip(*columns.values(), strict=True):
        rows = dict(zip(columns, group, strict=True))
        old = follow.game(rows)
        ref = rows['wide0']
        gaps = None
        if ref['root'] and old['picks']['cross']['delta'] is not None:
            columns_by_world = []
            for w in (0, 1):
                for c in (0, 1):
                    role = 'wide' if w == c else 'cross'
                    pair = [rows[role+str(i)]['paths'][w] for i in (0, 1)]
                    columns_by_world.append([value_gap(pair, h) for h in ('one', 'two')])
            gaps = np.array(columns_by_world).T
            require(abs(gaps[1].mean()/2 - old['picks']['cross']['delta']) < 1e-12,
                    'Different E1224 value gap')
        yield ref, gaps, [[rows[k+str(i)]['end'] for i in (0, 1)] for k in ('full', 'cut')]


def value_gap(pair, horizon):
    def leaf(p):
        if horizon in p:
            return p[horizon]['value']
        e = p['end']
        require(e['kind'] == 'terminal' and e['winner'] in ('corp', 'runner'), 'Missing horizon')
        return 1. if e['winner'] == 'runner' else -1.
    return leaf(pair[1])-leaf(pair[0])


def prior(path, grid, study):
    for a, b, r, c, lo, hi in archived(path, grid, study):
        values, _ = screen.tables((a, b, r, c))
        move = str(a['root']['moves'][0]) if a['root'] else '-1'
        gaps = None if values is None else values[:, 1]-values[:, 0]
        yield a, gaps, [[row['actual'][move] for row in (lo, hi)]]


def collect(path):
    original, current = read(path/'joint-e1223.json', JOINT), read(path/'turn-follow-e1224.json', CURRENT)
    shape = (3, 2, 3, N)
    gaps = np.zeros((*shape, 2, 4))
    eligible = np.zeros(shape, dtype=bool)
    wins, caps = np.zeros((2, *shape, 2)), np.zeros((2, *shape, 2))
    for k, study in enumerate((*pool.PINS, 1224)):
        for j, grid in enumerate('ab'):
            rows = (prior(path, grid, study) if k < 2 else archived_follow(path, grid, current['evidence']))
            expected = ((i, foe) for i in range(N) for foe in FOES)
            for (i, foe), (ref, values, ends) in zip(expected, rows, strict=True):
                require((i, foe) == (ref['index'], ref['corp']) and ref['turn'] == (3, 6)[(i+j)%2],
                        'Different opening schedule')
                key = (k, j, FOES.index(foe), i)
                if values is not None:
                    require(values.shape == (2, 4) and (np.abs(values) <= 2).all(), 'Wrong plan gap')
                    eligible[key] = True
                    gaps[key] = values
                for z, pair in enumerate(ends):
                    wins[(z, *key)] = [r['winner'] == 'runner' for r in pair]
                    caps[(z, *key)] = [r['winner'] is None for r in pair]
        # Reconstruct the original follow-minus-coin effects, before
        # harmonizing the old strict argmax convention on ties.
        for scope in ('transfer', 'hard', 'all'):
            rivals = SCOPES[scope]
            gap = gaps[k][:, rivals][..., 1, :].mean(-1)
            diff = np.diff(wins[:, k][:, :, rivals], axis=-1)[..., 0]
            if k < 2:
                scores = original[('original', 'fresh')[k]][scope]['wins']
                change = np.where(eligible[k][:, rivals], (gap > 0)-.5, 0.)
                require((change*diff[0]).sum() == scores['follow']-scores['sample'], 'Different E1223 result')
            else:
                old = current['panels'][scope]['effects']
                for z, name in enumerate(('cross', 'short')):
                    require(abs(50*(np.sign(gap)*diff[z]).mean()-old[name]['pp']) < 1e-9,
                            'Different E1224 result')
    return gaps, eligible, wins, caps


def effects(probs, plays, caps):
    """Use common signed weights for paired wins and worst-case bounds on caps."""
    weights = {k: (p-.5)[None] for k, p in probs.items() if k != 'coin'}
    weights.update({'learned_vs_'+k: weights['learned']-weights[k] for k in ('one', 'two', 'shuffled')})
    if len(plays) == 2:
        # Each gain compares to a fair draw on that execution schedule.
        full = weights['learned'][0]
        weights['learned_cut'] = np.stack((np.zeros_like(full), full))
        weights['learned_extra'] = np.stack((full, -full))
    for name, w in weights.items():
        signed = w[..., None]*np.array([-1., 1.])
        values = (plays[:len(w)]*signed).sum((0, -1))
        flips = caps[:len(w)]*signed
        bounds = [float(100*(values.sum()+extreme(flips, 0).sum())/values.size)
                  for extreme in (np.minimum, np.maximum)]
        yield name, (values, bounds)


def panel(keys, draws, picks, wins, caps, eligible, foes):
    # Collapse the same grids and opponents at each registration before resampling.
    probs = {k: v[:, foes] for k, v in picks.items()}
    plays, events = wins[:, :, foes], caps[:, :, foes]
    contrasts = dict(effects(probs, plays, events))
    estimates = pool._summaries(keys, draws, {k: v.mean((0, 1)) for k, (v, _) in contrasts.items()})
    for name, (values, bounds) in contrasts.items():
        estimates[name].pop('leave_one_family_pp')
        estimates[name].update(cap_range_pp=bounds, by_grid_pp=(100*values.mean((1, 2))).tolist())
    totals = {name: [float(((1-p)*w[..., 0]+p*w[..., 1]).sum()) for w in plays]
              for name, p in probs.items()}
    return dict(games=probs['coin'].size, usable=int(eligible[:, foes].sum()),
                caps=events.sum((1, 2, 3, 4)).tolist(), wins=totals, effects=estimates)


def report(path):
    gaps, eligible, wins, caps = collect(path)
    pairs = [fitting(gaps[:2], eligible[:2], i, 1496+i) for i in range(N)]
    fits = np.stack([coeff for coeff, _ in pairs])
    picks = policies(gaps, fits)
    keys = pool.families()
    draws = pool.resample(keys, draws=10000)
    studies = {}
    for k, tag in enumerate(('1219', '1222', '1224')):
        n = 2 if k == 2 else 1
        studies[tag] = {name: panel(keys, draws, {a: p[k] for a, p in picks.items()},
                                   wins[:n, k], caps[:n, k], eligible[k], foes)
                        for name, foes in SCOPES.items()}
    return dict(primary='1224 transfer learned_vs_two', shuffles=SHUFFLES,
                eligible_training=int(eligible[:2, :, :2].sum()),
                fit_range=[min(n for _, n in pairs), max(n for _, n in pairs)],
                learned_mean=fits[:, 0].mean(0).tolist(), learned_min=fits[:, 0].min(0).tolist(),
                learned_max=fits[:, 0].max(0).tolist(), shuffled_mean=fits[:, 1:].mean((0, 1)).tolist(),
                studies=studies)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path', type=Path)
    print(json.dumps(report(cli.parse_args().path), sort_keys=True, allow_nan=False))
