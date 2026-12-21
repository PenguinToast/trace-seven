"""E1216. Do full turns give better credit for the move that began them?

Use three E1206 continuations for every candidate. Score on *different*
actual continuations of the same fixed position. Keep all games including
the ones that ended before a root. No reweighting or teacher targets.
"""
from argparse import ArgumentParser
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from turn_horizon import FIELD, TURNS
from turn_returns import RECEIPTS, check, locked, read, receipts, regular, require


N = 144
METHODS = ('ordinary', 'skip', 'main', 'turn', 'two', 'blend')
COLS = ('risk', 'limit', 'noise', 'alignment', 'select', 'rms2')


def returns(tape, turn, outcome):
    """Tail[k] skips k subsequent voluntary estimates before restarting lambda."""
    require(type(turn) is int and outcome in (-1, 1), 'Need a real terminal label')
    n = len(tape)
    tail = np.empty(n+1)
    tail[n] = outcome
    horizons = [n, n, n]
    for i in range(n-1, -1, -1):
        when, main, value = tape[i]
        require(when >= turn and -1 <= value <= 1 and type(main) is bool, 'Bad landmark')
        tail[i] = value + .8*(tail[i+1]-value)
        if main:
            for j in range(min(when-turn, 2)+1):
                horizons[j] = i
    # A missing landmark selects the exact terminal, even on a short line.
    return tail, (0, min(n, 1), *horizons)


def other(x):
    """Leave the current future out, with repeats on the last axis."""
    require(x.shape[-1] == 3 and np.isfinite(x).all(), 'Need three finite continuations')
    return (x.sum(axis=-1, keepdims=True)-x)/2


def terms(t, z):
    """Express t and z as changes in Runner win probability (alternative minus sampled)."""
    require(t.shape == z.shape and (np.abs(t) <= 1).all() and (np.abs(z) <= 1).all(),
            'Invalid paired forecasts')
    alignment = t*other(z)
    square = t*t
    persistent = t*other(t)
    return np.stack([square-2*alignment, persistent-2*alignment, square-persistent, alignment,
                     (t > 0)*other(z), square], axis=-1).mean(axis=-2)


def curve(x, y, z):
    """Coefficients for relative error of x + alpha (y - x). No fitted alpha."""
    d = y-x
    common = 2*d*(other(x)-other(z))
    noise = 2*d*(x-other(x))
    return np.stack([common, noise, d*d], axis=-1).mean(axis=-2)


def donor_totals(matrix):
    """Sum eligible recipients' mean losses over every *other* donor root.

    Return full-sample total followed by delete-one totals, dropping both
    the deleted recipient and every use of its two action delays as a donor.
    """
    n = len(matrix)
    require(n >= 3 and matrix.shape == (n, n) and np.isfinite(matrix).all(), 'Bad lag matrix')
    m = matrix.copy()
    np.fill_diagonal(m, 0.)
    total = m.sum()
    return np.r_[total/(n-1), (total-m.sum(axis=0)-m.sum(axis=1))/(n-2)]


def forecasts(rows):
    """Input one nonempty stratum of eligible games × three paired continuations."""
    n = len(rows)
    scores = np.zeros((n, 3, len(METHODS)))
    delays = np.zeros((n, 3, 2, 5), dtype=np.int64)
    result = np.zeros((n, 3))
    tails = {}
    for i, trio in enumerate(rows):
        require(len(trio) == 3 and all(r['root'] == trio[0]['root'] and r['turn'] == trio[0]['turn']
                                    for r in trio), 'Different roots')
        for k, row in enumerate(trio):
            for a, move in enumerate(row['root']['moves']):
                key = str(move)
                z = 1 if row['actual'][key]['winner'] == 'runner' else -1
                tail, lag = returns(row['tapes'][key], row['turn'], z)
                tails[i, k, a] = tail
                delays[i, k, a] = lag
                sign = a-.5
                result[i, k] += sign*z
                scores[i, k, :-1] += sign*tail[list(lag)]
    scores[:, :, -1] = .8*scores[:, :, 0]+.2*scores[:, :, 3]
    # Donor j provides the two move delays for the same replica and role.
    # If the donor never saw a later main choice use its terminal ordinal.
    # If the recipient ends sooner, pad with the recipient's own terminal.
    control = np.zeros((n, n, 3))
    terminal = np.zeros_like(delays, dtype=bool)
    for (i, k, a), tail in tails.items():
        lag = np.minimum(delays[:, k, a, 3], len(tail)-1)
        control[i, :, k] += (a-.5)*tail[lag]
        terminal[i, k, a] = delays[i, k, a] == len(tail)-1
    require(np.array_equal(control[np.arange(n), np.arange(n)], scores[:, :, 3]),
            'Delay does not reproduce turn target')
    return scores, result, control, delays, terminal


def group(rows):
    scores, z, control, delays, terminal = forecasts(rows)
    values = {}
    x = scores[:, :, 0]
    for i, name in enumerate(METHODS):
        y = scores[:, :, i]
        metrics = terms(y, z)
        for j, label in enumerate(COLS):
            values[name+'_'+label] = metrics[:, j]
        if i:
            for j, label in enumerate(('persistent_slope','noise_slope','quadratic')):
                values[name+'_'+label] = curve(x, y, z)[:, j]
    values['signal'] = (z*other(z)).mean(axis=1)
    donor = (control**2 - 2*control*other(z)[:, None, :]).mean(axis=2)
    data = {k: np.r_[v.sum(), v.sum()-v] for k, v in values.items()}
    data['shuffled_risk'] = donor_totals(donor)
    for name in (*METHODS[1:], 'shuffled'):
        data[name+'_vs_ordinary'] = data[name+'_risk']-data['ordinary_risk']
    data['turn_vs_shuffled'] = data['turn_risk']-data['shuffled_risk']
    data['turn_vs_main'] = data['turn_risk']-data['main_risk']
    require(np.allclose(data['blend_vs_ordinary'],
                        .2*(data['turn_persistent_slope']+data['turn_noise_slope'])+.04*data['turn_quadratic']),
            'Incorrect blend identity')
    return data, delays, terminal


def estimate(total, denominators):
    theta = total/denominators
    deleted = theta[1:]
    n = len(deleted)
    se = np.sqrt((n-1)/n*np.square(deleted-deleted.mean()).sum())
    return dict(mean=float(theta[0]), interval95=[float(theta[0]-1.96*se), float(theta[0]+1.96*se)])


def load(directory, grid):
    refs, _ = locked(directory, grid)
    data, digests = [], []
    for replica in (1, 2, 3):
        root, previous = receipts(directory, grid, replica)
        folder = directory/f'turn-returns-e1216-{grid}-{replica}'
        raw = regular(folder/'complete.json').read_bytes()
        digests.append(sha256(raw).hexdigest())
        meta = json.loads(raw)
        require(meta['spec'] == dict(grid=grid, replica=replica, receipt=RECEIPTS[grid][replica-1],
                collector=sha256(regular(HERE/'turn_returns.py').read_bytes()).hexdigest())
                and set(meta['files']) == set(previous['files']) and meta['counts'] == previous['rows'],
                'Wrong replay or collector')
        records = []
        for start in range(0, N, 16):
            name = f'{replica}-{start}.json'
            rows = read(folder/name, meta['files'][name])
            check(rows, read(root/name, previous['files'][name]), refs[3*start:3*start+48], replica)
            records.extend(rows)
        require(len(records) == N*len(FIELD), 'Incomplete field')
        data.append(records)
    return list(zip(*data, strict=True)), digests


def summarize(strata):
    totals = defaultdict(lambda: np.zeros(N+1))
    delays, terminal = [], []
    counts = np.zeros(N, dtype=int)
    for ids, data, lag, ended in strata:
        require(len(set(ids)) == len(ids) and all(0 <= i < N for i in ids), 'Repeated pairing')
        # Each stratum has 72 scheduled games including ineligible ones.
        # Removing a no-root case leaves all its stratum's numerators fixed.
        locations = 1+np.array(ids)
        for name, sums in data.items():
            totals[name] += sums[0]
            totals[name][locations] += sums[1:]-sums[0]
        delays.append(lag)
        terminal.append(ended)
        counts[ids] += 1
    size = len(strata)//2
    require(len(strata) == 2*size and size and counts.max() <= size, 'Missing balancing stratum')
    den = np.r_[N*size, np.full(N, (N-1)*size)]
    d = np.concatenate(delays).reshape(-1, 5)
    t = np.concatenate(terminal).reshape(-1, 5)
    return dict(games=N*size, roots=int(counts.sum()),
                lag={k: dict(terminal=int(t[:, j].sum()), n=len(d),
                             p10_p50_p90=np.quantile(d[:, j], [.1,.5,.9]).tolist(),
                             residual=float(np.mean(.8**d[:, j]))) for j,k in enumerate(METHODS[:-1])},
                estimates={k: estimate(v, den) for k,v in totals.items()})


def report(directory):
    pins, groups = {}, {}
    for grid in ('a', 'b'):
        data, pins[grid] = load(directory, grid)
        for foe in FIELD:
            for turn in TURNS:
                selected = [rows for rows in data if rows[0]['corp'] == foe and rows[0]['turn'] == turn]
                require([rows[0]['index'] for rows in selected] ==
                        [i for i in range(N) if TURNS[(i+int(grid == 'b'))%2] == turn], 'Unbalanced assignments')
                eligible = [rows for rows in selected if rows[0]['root']]
                ids = [rows[0]['index'] for rows in eligible]
                groups[grid, foe, turn] = (ids, *group(eligible))
    sub = [('all', 'ab', FIELD), ('transfer', 'ab', FIELD[:2]), *((f, 'ab', [f]) for f in FIELD),
           ('a', 'a', FIELD), ('b', 'b', FIELD)]
    return dict(receipts=pins, panels={name: summarize([item for (grid, foe, _), item in groups.items()
                                               if grid in grids and foe in foes]) for name, grids, foes in sub})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    print(json.dumps(report(cli.parse_args().directory), sort_keys=True, allow_nan=False))
