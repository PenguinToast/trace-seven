"""Measure common changes to action distributions on identical visible histories."""
import numpy as np

from circuit_rule import LANES, MID, ROUNDS, SEEDS, TREATMENT, require


def totals(keys, start, end, seat, *, mid=None):
    """Per-game sufficient statistics. Columns in base A/B, fast A/B order."""
    keys = np.asarray(keys)
    n = keys[:, 2]
    head = np.cumsum(n)-n
    mask = keys[:, 1] == seat
    require(len(keys) and mask.any() and start.shape == end.shape == (4, n.sum())
            and (n > 1).all(), 'Expected four policies on voluntary menus')
    games, group = np.unique(keys[mask, 0], return_inverse=True)
    require(len(games) > 1, 'Need multiple games per tape')

    def by_game(x):
        return np.bincount(group, weights=np.add.reduceat(x, head)[mask], minlength=len(games))

    def mode(p):
        # First maximum in the original legal order. Absolute indices
        # are comparable between policies on this same sequence.
        ties = p == np.repeat(np.maximum.reduceat(p, head), n)
        return np.minimum.reduceat(np.where(ties, np.arange(p.size), p.size), head)

    out = {'n': np.bincount(group).astype(float)}
    require(mid is None or mid.shape == start.shape, 'Expected the matching midpoint')
    shift = end - start
    for i, d in enumerate(shift):
        out[f'step{i}'] = by_game(.5*np.abs(d))
        out[f'energy{i}'] = by_game(d*d)
        original = mode(start[i])
        changed = (mode(end[i]) != original)[mask]
        out[f'switch{i}'] = np.bincount(group, weights=changed, minlength=len(games))
        if mid is not None:
            first, last = mid[i]-start[i], end[i]-mid[i]
            out[f'early{i}'] = by_game(.5*np.abs(first))
            out[f'late{i}'] = by_game(.5*np.abs(last))
            # Count directions that actually reverse. The factor 1/2
            # removes the extra outbound and return legs from path length.
            out[f'undo{i}'] = .5*(out[f'early{i}']+out[f'late{i}']-out[f'step{i}'])
            reverted = ((mode(mid[i]) != original)[mask]) & ~changed
            out[f'returned{i}'] = np.bincount(group, weights=reverted, minlength=len(games))
    for i in range(4):
        for j in range(i+1, 4):
            out[f'dot{i}{j}'] = by_game(shift[i]*shift[j])
            gap = start[j]-start[i]
            # Each policy has its own starting point. Moving toward one
            # another along this old difference can yield negative alignment.
            out[f'axis{i}{j}'] = by_game(gap*gap)
            out[f'left{i}{j}'] = by_game(gap*shift[i])
            out[f'right{i}{j}'] = by_game(gap*shift[j])
            for name, ps in [('before', start), ('after', end)]:
                out[f'{name}{i}{j}'] = by_game(.5*np.abs(ps[i]-ps[j]))
    return out


def measure(values):
    total = values['n']
    result = {}
    for label, pairs in [('base', [(0, 1)]), ('fast', [(2, 3)]),
                         ('across', [(0, 1), (0, 3), (1, 2), (2, 3)]),
                         ('within', [(0, 2), (1, 3)])]:
        group = {}
        for name in ('before', 'after'):
            group[name] = 100*sum(values[f'{name}{i}{j}'] for i, j in pairs)/(len(pairs)*total)
        group['gap_change'] = group['after']-group['before']
        dot = sum(values[f'dot{i}{j}'] for i, j in pairs)
        denom = sum(np.sqrt(values[f'energy{i}']*values[f'energy{j}']) for i, j in pairs)
        require(np.all(denom > 0), 'No movement in this pair')
        group['cosine'] = dot/denom
        # Project once per pair after aggregating all moves. Pool the
        # adjusted dot products with the same norm weighting as above.
        axis = sum(values[f'axis{i}{j}'] for i, j in pairs)
        if all(np.all(values[f'axis{i}{j}'] > 0) for i, j in pairs):
            closure = removed = norms = 0
            for i, j in pairs:
                scale = values[f'axis{i}{j}']
                left, right = values[f'left{i}{j}'], values[f'right{i}{j}']
                closure += left-right
                removed += left*right/scale
                uu = values[f'energy{i}']-left*left/scale
                vv = values[f'energy{j}']-right*right/scale
                norms += np.sqrt(np.maximum(uu, 0)*np.maximum(vv, 0))
            group['gap_projection_pct'] = 100*closure/axis
            if np.all(norms > denom*1e-10):
                group['residual_cosine'] = (dot-removed)/norms
        if len(pairs) == 1:
            extra = ('early', 'late', 'undo', 'returned') if 'early0' in values else ()
            for name in ('step', 'switch', *extra):
                group[name] = 50*sum(values[f'{name}{i}'] for i in pairs[0])/total
            if extra:
                require(np.all(group['early'] > 0), 'Cannot measure reversals without initial movement')
                group['reversed_pct'] = 100*group['undo']/group['early']
        result[label] = group
    return result


def summary(tapes, *, draws=4000):
    rng = np.random.default_rng(872)
    values = {}
    for tape in tapes:
        n = len(tape['n'])
        weights = np.vstack((np.ones(n), rng.multinomial(n, [1/n]*n, size=draws)))
        for key, v in tape.items():
            values[key] = values.get(key, 0) + weights @ v
    report = measure(values)
    groups = {name: {k: [x[0], *np.quantile(x[1:], [.025, .975])] for k, x in row.items()}
              for name, row in report.items()}
    return dict(menus=int(values['n'][0]), games=sum(len(t['n']) for t in tapes), groups=groups,
                by_tape=[measure({k: v.sum() for k, v in tape.items()}) for tape in tapes])


def compare(data, age):
    order = [(job, LANES[(1-TREATMENT[job]) ^ fast]) for fast in range(2) for job in SEEDS]

    def read(arm, when):
        return np.stack([data[arm, job, lane, when] for job, lane in order]).astype(np.float64)

    require(age in (MID, ROUNDS), 'Expected a midpoint or endpoint')
    return {side: summary([totals(data[arm], read(arm, 0), read(arm, age), seat,
                                  mid=read(arm, MID) if age == ROUNDS else None) for arm in 'ab'])
            for seat, side in enumerate(('corp', 'runner'))}
