"""Can the Runner match a continuation to the move while holding both marginals fixed?

Run turn_coordination.py .neural under the E1223 CPU environment. Read
historical evidence only. The two scoring horizons execute the same
two-turn policies. No new simulations, policy fits or confirmation data.
"""
from argparse import ArgumentParser
from math import fsum
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from span_window import _bind
import turn_joint_pool as pool
from turn_returns import read
import turn_script as script

FIELDS = ('one', 'two', 'reverse_one', 'reverse_two')
FOES = ('medium', 'guarded', 'hard')
SCOPES = dict(transfer=(0, 1), hard=(2,), medium=(0,), guarded=(1,), all=(0, 1, 2))


def contrast(x):
    return fsum((x[0, 0], x[1, 1], -x[0, 1], -x[1, 0]))


def pairing(t):
    """+1 pairs A with 0 and B with 1. -1 swaps. Zero draws independently."""
    if t is None:
        return np.zeros(4)
    require(t.shape == (2, 2, 2) and (np.abs(t) <= 1).all(), 'Expected two complete forecast matrices')
    signs = np.sign([contrast(x) for x in t])
    prefer = np.sign(t[:, :, 0]-t[:, :, 1])
    reversal = prefer[:, 0]*prefer[:, 1] < 0
    return np.r_[signs, signs*reversal]


def score(t, z):
    # A fair opening followed by a matched stream puts probability 1/2
    # on two cells, versus 1/4 on all four for independent randomization.
    # Retain E1223's original columns for its per-opponent cross-checks.
    return [*pool.outcomes(t, z), t is not None, z[0].mean() if t is None else z.mean(),
            contrast(z)/4, *pairing(t)]


def archived(path, grid, which):
    """Authenticate the original batch bytes without launching today's evaluator.

    E1219's diagonal was already covered by E1202. The remaining
    manifests are pinned by the standalone reports, including E1222's
    independently drawn diagonal. Validate every batch against its root.
    """
    pins = read(path/f'turn-script-e{which}.json', pool.PINS[which])['evidence'][grid]
    base, _ = script.sim.locked(path, grid)
    jobs = [{k: r[k] for k in ('index', 'corp', 'turn')} for r in base]
    require([(r['index'], r['corp']) for r in base] == [(i, f) for i in range(144) for f in FOES],
            'Changed grid')
    roles = pool.fresh.ROLES
    names = [f'{i}.json' for i in range(0, 144, 16)]
    original = which == 1219
    require(set(pins) == set(roles[1:] if original else roles), 'Incomplete collector evidence')
    root = path if original else path/pool.fresh.NAME
    columns = [base] if original else []
    for role in roles[len(columns):]:
        old = original and role == 'both'
        folder = root/(f'turn-factor-e1204-{grid}' if old else f'turn-script-e1219-{grid}-{role}')
        meta = read(folder/('result.json' if old else 'complete.json'), pins[role]['sha256'])
        require(set(meta['files']) == set(names) and meta['rows' if old else 'counts'] == pins[role]['counts'],
                'Incomplete historical batch')
        simulated = role in roles[:4]
        column = []
        for j, name in enumerate(names):
            rows = read(folder/name, meta['files'][name])
            part = slice(48*j, 48*j+48)
            pool.fresh.check_jobs(rows, jobs[part], simulated)
            if role == 'diagonal':
                for row in rows:
                    row['actual'] = pool.fresh.reference_keys(row)
            script.validate(rows, rows if role == 'diagonal' else columns[0][part], simulated)
            column.extend(rows)
        columns.append(column)
    return zip(*columns, strict=True)


def join(path):
    require(tuple(pool.trial.FIELD) == FOES, 'Changed opponent order')
    capped = []

    def evidence(folder, grid, which):
        for a, b, r, c, low, high in archived(folder, grid, which):
            if a['root']:
                for i, move in enumerate(a['root']['moves']):
                    for p, row in enumerate((low, high)):
                        if row['actual'][str(move)]['winner'] is None:
                            capped.append(([which, grid, a['corp'], a['index'], move, p], i))
            yield a, b, r, c, low, high

    names = (*pool.NAMES, 'valid', 'independent', 'gap', *FIELDS)
    data, caps, missed = _bind(pool.join, NAMES=names, outcomes=score, evidence=evidence)(path)
    require(caps == [entry for entry, _ in capped], 'Inconsistent cap locations')
    return data[..., len(pool.NAMES):], capped, missed


def effects(signs):
    return np.r_[signs, signs[1]-signs[0]]


def panel(data, keys, draws, foes, studies, capped):
    ix = [list(pool.PINS).index(study) for study in studies]
    rows = np.take(data[ix], foes, axis=2)
    size = rows[..., 0].size
    signs = rows[..., 3:]
    delta = signs*rows[..., 2:3]
    changes = {name: delta[..., j] for j, name in enumerate(FIELDS)}
    changes['two_minus_one'] = changes['two']-changes['one']
    # Keep siblings, opponents and both shuffles together by registration.
    avg = {name: a.mean((0, 1, 2)) for name, a in changes.items()}
    estimates = pool._summaries(keys, draws, avg)
    low = np.zeros(len(avg))
    high = np.zeros_like(low)
    for (which, grid, foe, i, _, p), move in capped:
        f = FOES.index(foe)
        if which in studies and f in foes:
            direction = data[list(pool.PINS).index(which), 'ab'.index(grid), f, i, 3:]
            # Each cap currently counts as a loss. Let any subset flip to wins.
            flip = effects(direction)*(1 if move == p else -1)*25/size
            low += np.minimum(0, flip)
            high += np.maximum(0, flip)
    for j, (name, summary) in enumerate(estimates.items()):
        summary['cap_range_pp'] = [summary['pp']+low[j], summary['pp']+high[j]]
        summary['by_grid_pp'] = (100*changes[name].mean((0, 2, 3))).tolist()
        summary['net_wins'] = float(changes[name].sum())
    return dict(games=size, usable=int(rows[..., 0].sum()), independent_wins=float(rows[..., 1].sum()),
                paired=dict(zip(FIELDS, np.count_nonzero(signs, axis=(0, 1, 2, 3)).tolist(), strict=True)),
                changed_horizon=int((signs[..., 0] != signs[..., 1]).sum()), estimates=estimates)


def report(path):
    data, capped, missed = join(path)
    keys = pool.families()
    draws = pool.resample(keys, draws=10000)
    tests = dict(combined=tuple(pool.PINS), first=(1219,), repeat=(1222,))
    return dict(caps=capped, missed=missed, studies={
        tag: {k: panel(data, keys, draws, foes, studies, capped) for k, foes in SCOPES.items()}
        for tag, studies in tests.items()})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path', type=Path)
    print(json.dumps(report(cli.parse_args().path), sort_keys=True, allow_nan=False))
