"""E1208. Would averaging additional simulations improve move-value accuracy?

Use the E1204 crossing and fresh E1206 real continuations. No new model,
simulation, threshold fitting or access to confirmation results.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from plans_field import paired
from turn_factor_score import read
from turn_horizon import FIELD, HORIZONS
from turn_repeat_score import CROSSED, panel, signal


def moments(deltas, margins):
    """All MSE changes are relative to predicting equal win probabilities.

    The win-probability gap is half the difference of signed critic values.
    Cells 00 and 11 (also 01 and 10) share neither sampled world nor
    simulated policy draws. Same-row and same-column products would retain
    noise in estimates of the squared *mean* forecast.
    """
    require(len(deltas) >= 2 and len(margins) == 4 and all(-2 <= x <= 2 for x in margins),
            'Expected independent real repeats and a complete 2x2 crossing')
    a, b, c, d = [m/2 for m in margins]
    predicted = (a+b+c+d)/4
    square = (a*d+b*c)/2
    cross = predicted*sum(deltas)/len(deltas)
    return dict(signal=signal(deltas), mean_square=square, alignment=cross,
                four=predicted**2-2*cross, limit=square-2*cross,
                reducible=predicted**2-square)


def summarize(items):
    """Each registered matchup carries both grids, every foe and every repeat."""
    require(items, 'Empty panel')
    labels = tuple(items[0][1])
    require(all(tuple(row) == labels for _, row in items), 'Mismatched estimands')
    ids, inverse = np.unique([i for i, _ in items], return_inverse=True)
    totals = np.zeros((len(ids), len(labels)))
    np.add.at(totals, inverse, [list(row.values()) for _, row in items])
    n = np.bincount(inverse)
    weights = np.random.default_rng(1208).multinomial(len(ids), np.ones(len(ids))/len(ids), size=10000)
    draws = (weights @ totals)/(weights @ n)[:, None]
    return dict(games=len(items), openings=len(ids),
                estimates={k: dict(mean=float(totals[:, j].sum()/len(items)),
                                   interval95=np.quantile(draws[:, j], [.025, .975]).tolist())
                           for j, k in enumerate(labels)})


def observations(ref, outcomes, values):
    # All untriggered games contribute exactly zero. No stratum or action
    # pair is selected by an outcome, price, card or level of confidence.
    root = ref['root']
    a, b = map(str, root['moves']) if root else ('-1', '-1')
    require(bool(root) == bool(values), 'Missing simulated forecasts')
    deltas = [int(r[b]['winner'] == 'runner')-int(r[a]['winner'] == 'runner') for r in outcomes]
    return {h: moments(deltas, values[h] if values else [0.]*4) for h in HORIZONS}


def contrasts(directory):
    """Compare horizons on the same paired real outcomes without refitting."""
    raw = [panel(directory, grid, 3) for grid in ('a', 'b')]
    require(raw[0][2] == raw[1][2], 'Incompatible continuation workers')
    data = raw[0][0]+raw[1][0]
    result = {}
    for name, foes in [('all', FIELD), ('transfer', FIELD[:2]), ('hard', ('hard',))]:
        rows = [dict(index=r['index'], **{arm: outcomes[str(move)] for arm, move in choices.items()})
                for r, choices, futures in data if r['corp'] in foes for outcomes in futures]
        require(len(rows) == 2*144*3*len(foes), 'Incomplete horizon comparisons')
        result[name] = {a+'_vs_'+b: paired(rows, a, b) for a, b in (
            ('two', 'next'), ('four_two', 'four_next'), ('four_one', 'four_next'), ('four_two', 'greedy'))}
    return result


def report(directory):
    rows, evidence, worker = [], {}, None
    for grid in ('a', 'b'):
        real, evidence[grid], code = panel(directory, grid, 3)
        forecasts, _, metadata = read(directory/f'turn-factor-e1204-{grid}', grid)
        require(metadata == CROSSED[grid] and (worker is None or worker == code), 'Changed evidence')
        worker = code
        for (ref, _, actual), (old, margins) in zip(real, forecasts, strict=True):
            require(ref == old and len(actual) == 3, 'Changed pairing or missing fresh draw')
            rows.append((ref, observations(ref, actual, margins)))
    require(len(rows) == 864, 'Wrong game count')
    panels = {}
    for name, foes in [('all', FIELD), ('transfer', FIELD[:2]), *((f, (f,)) for f in FIELD)]:
        panels[name] = {h: summarize([(r['index'], table[h]) for r, table in rows if r['corp'] in foes])
                        for h in HORIZONS}
    return dict(forecasts=CROSSED, actual=evidence, panels=panels)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('--contrasts', action='store_true', help='Score direct head-to-head win differences')
    args = cli.parse_args()
    print(json.dumps((contrasts if args.contrasts else report)(args.directory), sort_keys=True, allow_nan=False))
