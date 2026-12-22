"""E1322. Estimate sensitivity to the set of deck families in the horizon study.

Read only a published Unroll attempt. Keep the original replication rule,
including both seats' adverse results, separate from these diagnostics.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import order_replication as compare
from span_window import _bind
import unroll_results as trial

NAMES = ('parent', 'hard_control', 'base', 'unroll')
align = _bind(compare.crossover, NAMES=NAMES)


def families(rows, grids):
    corp, runner = (sorted({f[i] for f in grids[0]['families']}) for i in (0, 1))
    require(len(grids) == len({g['key'] for g in grids}) == 2
            and len(corp) == len(runner) == 12, 'Incomplete or repeated grid')
    order = [(c,r) for c in corp for r in runner]
    weights = compare.weights()
    out = []
    for row in rows:
        key = tuple(row[k] for k in ('update', 'seat', 'opponent'))
        scores = align(grids, key, order)
        rivals = len(trial.paired.GROUPS[key[2]])
        require(dict(zip(NAMES, scores.sum((0, 2)), strict=True)) == row['wins']
                and row['games'] == rivals*288, 'Changed score total')
        parent, control, base, unroll = scores.transpose(1, 0, 2)
        deltas = dict(unroll_minus_base=unroll-base, unroll_minus_parent=unroll-parent,
                      base_minus_parent=base-parent, unroll_minus_control=unroll-control)
        estimates = {k: compare.effect(v, rivals, weights) for k, v in deltas.items()}
        gap = estimates['unroll_minus_base']
        observed = row['unroll_minus_base']
        require(abs(gap['pp'] - observed['pp']) < 1e-8 and gap['net'] == observed['net_by_grid'],
                'Changed direction or scale')
        out.append(dict(key=key, estimates=estimates))
    return out


def report(attempt):
    result, grids, pin = compare.read(trial, attempt, 'unroll')
    return dict(publication=pin, replication=result['replication'], reach=result['reach'],
                comparisons=families(result['summary'], grids))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt), allow_nan=False, sort_keys=True))
