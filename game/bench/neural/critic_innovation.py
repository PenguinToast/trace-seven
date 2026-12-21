"""E930. Do changes in a seat's win forecast persist to the outcome?

Run critic_innovation.py from the operator game directory with -IB and one
BLAS thread. Fit once on E510. E516 uses the same registrations but other
realizations. E916 supplies recent, independently sampled midpoint histories.
No tapes, checkpoint loads, fitting on evaluation games or policy inputs.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from credit_risk import estimate
from paired_credit import advantage
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load, require


PIN = '5bec94fcf1426a7ef2e4e5d99a81d4e44eef475e31a024b73eb68f09e11c4bf4'
# Signed values are twice the probability minus one. Partition changes at
# 1, 4 and 16 percentage points, all measured before the current action.
CUTS = (.02, .08, .32)
WIDTH = len(CUTS)+1
N, BRIER, FLAT, ADAPT, TARGET, BASE, ONE, MANY, ENERGY, CROSS, DIFFERENCE = range(11)


def innovations(value):
    d = np.diff(value, prepend=value[0])
    return d, np.searchsorted(CUTS, np.abs(d))


def moments(value, result):
    """A calibrated conditional expectation has zero future residual in each band."""
    d, band = innovations(value)
    items = (d != 0, d*d, d*(result-value), d*np.diff(value, append=result))
    return np.stack([np.bincount(band, weights=w, minlength=WIDTH) for w in items])


def actor(value, result, corrected):
    """Use corrected future bootstraps only. Preserve the actual pre-action baseline."""
    return advantage(corrected, result) + (corrected-value)


def measure(rows, side, gains=None, recent=False):
    a = rows[rows[:, 1] == side]
    if not recent:
        a = a[a[:, 2] > 1]
    require(len(a) and np.isfinite(a).all() and np.all(a[:, 0] == a[0, 0])
            and a[0, 4] in (-1, 1) and np.all(a[:, 4] == a[0, 4])
            and np.all(np.abs(a[:, 5]) <= 1), 'Invalid decision history')
    value, result = a[:, 5].astype(float), a[0, 4]
    stats = moments(value, result)
    if gains is None:
        return stats
    # Both tables hold a chosen logit change already centered on the menu.
    # E516 evaluates an independent sibling's one-update movement. E916
    # evaluates a 120-update direction at the current policy, on fresh games.
    direction = a[:, 6 if recent else 8].astype(float)
    delta, band = innovations(value)
    one, many = gains[side]
    flat = np.clip(value+one*delta, -1, 1)
    adapt = np.clip(value+many[band]*delta, -1, 1)
    base = advantage(value, result)
    large = actor(value, result, adapt)
    small = actor(value, result, flat)
    # With a constant one-step shrinkage, actor credit changes only by
    # rescaling the nonterminal TD terms. The terminal TD stays intact.
    require(-1 <= one <= 0, 'Expected interpolation without value clipping')
    last = (result-value[-1]) * np.power(.8, np.arange(len(value)-1, -1, -1))
    require(np.max(abs(small-base-.2*one*(base-last))) < 1e-12, 'Inconsistent terminal credit')

    def brier(v):
        return np.square(v-result).sum()/4

    return np.r_[len(a), brier(value), brier(flat), brier(adapt), direction @ (result-value),
                 direction @ base, direction @ small, direction @ large,
                 base @ base, base @ (large-base), np.square(large-base).sum(), stats.ravel()]


def fit(stats):
    _, mass, y, _ = stats
    require(np.all(mass > 0), 'Missing change band')
    return np.clip(y.sum()/mass.sum(), -1, 1), np.clip(y/mass, -1, 1)


def recent_rows(path, gains):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == PIN, 'Wrong E916 table')
    lanes = []
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        require(tuple(data['columns']) == ('game', 'seat', 'time', 'choices', 'result', 'value',
                                           'move', 'scale', 'mm', 'ms', 'ss'), 'Wrong E916 schema')
        for index in range(4):
            rows = data[f'lane{index}']
            keys, starts = np.unique(rows[:, 0], return_index=True)
            require(np.array_equal(keys, np.arange(2, GAMES, 5)) and np.all(rows[:, 3] > 1)
                    and np.all(np.diff(rows[:, 0]) >= 0), 'Changed midpoint sample')
            lanes.append([[measure(game, seat, gains, True) for seat in range(2)]
                          for game in np.split(rows, starts[1:])])
    return np.asarray(lanes)


def interval(x):
    return [float(x[0]), *np.quantile(x[1:], [.025, .975]).tolist()]


def summary(lanes, draws, one):
    """Fit and directions are fixed. Resample the same registrations across all lanes."""
    total = draws @ lanes.sum(0)
    n = total[:, N]
    stats = total[:, DIFFERENCE+1:].reshape(len(total), 4, WIDTH)
    count, mass, moment, following = stats.transpose(1, 0, 2)
    report = dict(choices=int(n[0]), transitions=count[0].astype(int).tolist(),
                  gain=[interval(x) for x in (moment/mass).T],
                  next_gain=(following[0]/mass[0]).tolist(),
                  brier=total[0, BRIER]/n[0],
                  nonterminal_scale=1+.2*one,
                  scale_share=interval(total[:, CROSS]**2 / (total[:, ENERGY]*total[:, DIFFERENCE])),
                  relative_actor_change=np.sqrt(total[0, DIFFERENCE]/total[0, ENERGY]))
    for name, score in [('scale_only', None), ('uniform', ONE), ('by_size', MANY)]:
        error = []
        for lane in lanes:
            scale = 1000*len(lane)/lane[:, N].sum()
            target = scale*lane[:, TARGET]
            candidate = lane[:, score] if score else lane[:, BASE]*(1+.2*one)
            risk = [estimate(scale*x, target, draws)['risk'] for x in (lane[:, BASE], candidate)]
            error.append(risk[1]-risk[0])
        change = np.mean(error, axis=0)
        report[name] = dict(risk_change=interval(change), risk_per_lane=np.array(error)[:, 0].tolist())
        if score is None:
            scale_only = change
        else:
            loss = FLAT if score == ONE else ADAPT
            report[name].update(brier_change=interval((total[:, loss]-total[:, BRIER])/n),
                                risk_vs_scale=interval(change-scale_only))
    report['size_vs_uniform'] = interval((total[:, ADAPT]-total[:, FLAT])/n)
    return report


def report(root):
    folder = root/'update-e510'
    train = load(folder, ORDERED, measure=measure)
    gains = [fit(stats) for stats in train.sum((0, 1))]
    output = dict(fit={name: [one, many.tolist()] for name, (one, many) in zip(SIDES, gains, strict=True)})
    older = load(folder, SOURCES['cloud-curve-e398'], measure=lambda a, i: measure(a, i, gains))
    newer = recent_rows(root/'drift-e916.npz', gains)
    rng = np.random.default_rng(930)
    for name, data, n in [('E516', older, GAMES), ('E916', newer, 86)]:
        require(data.shape == (4, n, 2, DIFFERENCE+1+4*WIDTH), 'Wrong group size')
        draws = rng.multinomial(n, np.full(n, 1/n), size=4000)
        paired = np.vstack((np.ones(n, dtype=int), draws))
        output[name] = {side: summary(data[:, :, i], paired, gains[i][0]) for i, side in enumerate(SIDES)}
    return output


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), allow_nan=False, indent=2))
