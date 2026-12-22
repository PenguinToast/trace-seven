"""E1446. Does the alternate-list score generalize to four later policies?

Run variant_repeat.py ADVANCE_ZERO_SHA256 in the E1433 CPU environment
after Advance publishes all four starting panels. No planning games or
changes to the training queue. All three evaluations use identical weights.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import align, resample
from checkpoint_window import digest, regular, require
import circuit_panels as panels
import fork_redraw as redraw
from span_window import _bind
import variant_transfer as variant


REPEAT = '9d44f2c41d09ff2d5626772bd73d94a7d4881702cb49c2764bba797f9ec31b19'
SELECTION = 'c7a9903357433439e6348cb128539e9c2e63bf6b69652f5dc1b14393eaa43afa'


def panels_at_endpoint(pin):
    repeat, second, first = redraw.evaluate('ordinary', include_original=True)
    require(digest(redraw.ROOT/'ordinary.json') == REPEAT, 'Changed E1407 redraw')
    prior = panels.study(traverse=True)
    old = regular(prior.root/'through-240.json')
    require(digest(old) == repeat['primary'], 'Wrong Traverse scores')
    earlier = json.loads(old.read_bytes())
    app = panels.study(advance=True)
    attempt, = app.plan.TARGET.absolute().glob('attempt-*')
    require(digest(regular(attempt/'selection.json')) == SELECTION, 'Wrong Advance attempt')
    last = regular(app.root/'through-0.json').read_bytes()
    require(sha256(last).hexdigest() == pin, 'Changed Advance starting panel')
    third = {}

    def grid(name, points, ref, play, field):
        require(not play and name in app.rule.SEEDS, 'Expected read-only development scores')
        caches, rows = panels.grid(name, points, ref, False, field)
        third[name] = rows
        return caches, rows

    fresh = _bind(panels.run, grid=grid)(attempt, 0, False, app)
    require(json.loads(json.dumps(fresh, allow_nan=False)) == json.loads(last)
            and fresh['reference'] == earlier['reference'] == repeat['reference']
            and fresh['linux_reference'] == earlier['linux_reference']
            and app.plan.PAST_SHA == prior.plan.PAST_SHA, 'Inconsistent reports or opponents')
    controls = {sha for proof in (earlier, repeat, fresh)
                for row in proof['controls'].values() for sha in row.values()}
    require(len(controls) == 24 and len(set(first) | set(redraw.GRIDS.values()) | set(third)) == 6,
            'Reused deals or controls')
    order = tuple(app.rule.SEEDS)
    series = [(first, 240), (second, 240), ({j: third[j] for j in order}, 0)]
    weights, tables = [], []
    for groups, age in series:
        weights.append(tuple(row[lane, age]['sha'] for row in groups.values() for lane in redraw.LANES))
        _, data = align(groups, [age])
        tables.append(data)
    require(len(set(weights)) == 1 and len(set(weights[0])) == 4, 'Changed learner or order')
    return {k: np.stack([t[k][:, 0] for t in tables]) for k in tables[0]}


def endpoint(table):
    require(table.shape == (3, 4, 144, 2, 4) and np.isin(table, [0, 1]).all()
            and np.array_equal(table[:, ::2, :, 1], table[:, 1::2, :, 1]), 'Wrong matched grids')
    outcomes, summary = {}, {}
    for field in ('hard', 'medium', 'guarded', 'past', 'transfer'):
        rivals = variant.transfer.history.FIELDS[field]
        x = np.take(table, rivals, axis=-1)
        net, control = x[..., 0, :], x[:, ::2, :, 1, :]
        gap = 100*(control.mean((1, 3)) - net.mean((1, 3)))
        outcomes[field+'_gap'] = gap.mean(0)
        summary[field] = dict(wins=net.sum((1, 2, 3)).tolist(), n_each=net[0].size,
                              controls=control.sum((1, 2, 3)).tolist(), n_controls=control[0].size,
                              gap_pp=float(gap.mean()))
    return outcomes, summary


def strength(raw):
    """Pair siblings with their one control before combining shuffles."""
    keys = sorted(variant.transfer.families())
    variant.transfer.design(keys)
    draws = resample(keys, draws=8000)
    results = {}
    for seat, table in raw.items():
        _, counts = endpoint(table)
        for field, item in counts.items():
            x = np.take(table, variant.transfer.history.FIELDS[field], axis=-1)
            net = x[..., 0, :].mean((0, 3))
            control = x[:, ::2, :, 1, :].mean((0, 1, 3))
            item['learner_pct'] = (100*net.mean(1)).tolist()
            values = {'win': net.mean(0), 'vs_control': net.mean(0)-control}
            require(np.isclose(100*values['vs_control'].mean(), -item['gap_pp']), 'Unmatched control')
            for key, value in values.items():
                bounds = [np.quantile(100*(w @ value), [.025, .975]).tolist() for w in draws]
                item[key] = dict(pp=100*value.mean(), paired95=bounds[0], family95=bounds[1])
        results[seat] = counts
    return results


def report(pin):
    raw = panels_at_endpoint(pin)
    held, summary = {}, {}
    for seat, table in raw.items():
        held[seat], summary[seat] = endpoint(table)
    scores, _, draws = variant.prepare()
    return dict(advance=pin, repeat=REPEAT, source=variant.transfer.E1358, totals=summary,
                panels=variant.compare(scores, held, draws))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('pin')
    cli.add_argument('--strength-only', action='store_true')
    args = cli.parse_args()
    result = strength(panels_at_endpoint(args.pin)) if args.strength_only else report(args.pin)
    print(json.dumps(result, sort_keys=True, allow_nan=False))
