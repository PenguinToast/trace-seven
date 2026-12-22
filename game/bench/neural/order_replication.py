"""E1312. Compare Sequence and Cadence without pooling the selection decision.

From operator game/ run order_replication.py SEQUENCE_ATTEMPT CADENCE_ATTEMPT
on CPU after both complete. Rebuild both original reports before reusing
any outcomes. Crossed intervals condition on the four actual fitted pairs.
"""
from argparse import ArgumentParser
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cadence_results
from checkpoint_window import regular, require
from scorecard import SIDES
import sequence_results
from span_window import _bind


ORIGINAL = 'f28bfab267a500a2c58da1e466c5331c19430dcf4749ed504d26fb2775571b6b'
REPS = 8000
NAMES = ('parent', 'hard_control', 'base', 'sequence')


def read(module, attempt, name):
    """Save only scores and public family labels before the original reducer consumes them."""
    proof = regular(attempt/(name+'.verified.json')).read_bytes()
    pin = sha256(proof).hexdigest()
    require(name != 'sequence' or pin == ORIGINAL, 'Wrong original comparison')
    grids = []

    def capture(files, panels, *, slot, course):
        data = module.detail(files, panels, slot=slot, course=course)
        settings, deals = panels['direct']
        require(slot == len(grids) and settings['deals'] == f'{name}-{"ab"[slot]}-dev'
                and len(deals) == 144 and len(set(d.families for d in deals)) == 144,
                'Unexpected evaluation assignment')
        scores = {(r['update'], r['seat'], r['opponent']): deepcopy(r['_scores']) for r in data['rows']}
        grids.append(dict(key=settings['deals'], families=[d.families for d in deals], scores=scores))
        return data

    actual = _bind(module.report, detail=capture)(attempt)
    require(json.dumps(actual, sort_keys=True, allow_nan=False) ==
            json.dumps(json.loads(proof), sort_keys=True, allow_nan=False)
            and actual['games'] == 69_120 and len(grids) == 2, 'Different publication')
    return actual, grids, pin


def crossover(grids, key, order):
    """Align changed shuffles by physical deck family, never by row ordinal."""
    values = []
    for grid in grids:
        index = {pair: i for i, pair in enumerate(grid['families'])}
        require(set(index) == set(order) and len(index) == len(order) == len(grid['families']),
                'Changed family support')
        scores = grid['scores'][key]
        require(set(scores) == set(NAMES) and all(len(x) == len(order) for x in scores.values()),
                'Incomplete score grid')
        values.append([[scores[name][index[pair]] for pair in order] for name in NAMES])
    return np.array(values, dtype=np.float64)


def weights():
    """Same row and column draws across methods, seeds, shuffles and opponents."""
    rng = np.random.default_rng(1312)
    a, b = rng.multinomial(12, [1/12]*12, (2, REPS))
    return (a[:, :, None]*b[:, None, :]).reshape(REPS, 144).astype(float)/144


def effect(rows, rivals, sample):
    delta = rows.mean(0)*(100/rivals)
    matrix = delta.reshape(12, 12)
    # Leave each of the twelve Corp or Runner families out of all grids at once.
    leave = [(delta.sum()-matrix.sum(axis=i))/132 for i in (1, 0)]
    return dict(pp=float(delta.mean()), net=rows.sum(1).astype(int).tolist(),
                crossed95=np.quantile(sample@delta, [.025, .975]).tolist(),
                omit={seat: [float(x.min()), float(x.max())] for seat, x in zip(SIDES, leave, strict=True)})


def report(first, second):
    original, old, pin = read(sequence_results, first, 'sequence')
    fresh, new, repeat = read(cadence_results, second, 'cadence')
    require(original['replication']['passes'] is True and type(fresh['replication']['passes']) is bool,
            'Missing selection or new decision')
    grids = old + new
    devices = original['devices'] + fresh['devices']
    require(len({x['key'] for x in grids}) == 4 and len({d['seeds'][0] for d in devices}) == 4
            and len({d['initial'] for d in devices}) == 2
            and all(a['initial'] == b['initial'] and a['detail']['parent']['adam_steps'] ==
                    b['detail']['parent']['adam_steps'] for a, b in zip(devices[:2], devices[2:], strict=True)),
            'Unmatched parents or repeated draws')
    corp, runner = (sorted({f[i] for f in grids[0]['families']}) for i in (0, 1))
    require(len(corp) == len(runner) == 12, 'Incomplete registration')
    order = [(c, r) for c in corp for r in runner]
    sample = weights()
    rows = []
    for a, b in zip(original['summary'], fresh['summary'], strict=True):
        key = tuple(a[k] for k in ('update', 'seat', 'opponent'))
        require(key == tuple(b[k] for k in ('update', 'seat', 'opponent')), 'Different summaries')
        draws = crossover(grids, key, order)
        for v, summary in ((draws[:2], a), (draws[2:], b)):
            require(dict(zip(NAMES, v.sum((0, 2)), strict=True)) == summary['wins'],
                    'Reordered scores changed wins')
        parent, _, base, shared = draws.transpose(1, 0, 2)
        n = len(sequence_results.paired.GROUPS[key[-1]])
        contrasts = {'shared_minus_probe': shared-base, 'shared_minus_parent': shared-parent,
                     'probe_minus_parent': base-parent}
        comparisons = {}
        for name, difference in contrasts.items():
            comparisons[name] = dict(original=effect(difference[:2], n, sample),
                                     fresh=effect(difference[2:], n, sample),
                                     difference=effect(difference[2:]-difference[:2], n, sample))
        rows.append(dict(key=key, wins=b['wins'], paired=b['sequence_minus_base'], comparisons=comparisons))
    return dict(first=pin, second=repeat, replicated=fresh['replication'], contrasts=rows)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('first', type=Path)
    cli.add_argument('second', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.first, args.second), sort_keys=True, allow_nan=False))
