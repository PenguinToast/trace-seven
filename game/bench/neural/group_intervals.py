"""Combine paired opening intervals on independent two-parent grids.

Read only the verified operator JSON, never a worker checkpoint.
Pass the group, phase, tiling, shared, mechanics, balance or menu cost *.verified.json report.
"""
import argparse
import json
from math import hypot, isclose
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from scorecard import FINAL, TRANSFER


GROUPS = {'transfer': TRANSFER, 'medium+guarded': ('medium', 'guarded')}


def paired(rows, key):
    """Equal-sized independent grids. Keep opponents on a given opening clustered."""
    a, b = rows
    fields = ('update', 'seat', 'opponent', 'games', 'openings')
    require(all(a[f] == b[f] for f in fields) and a['openings'] == 144
            and a['games'] == 144*len(GROUPS.get(a['opponent'], (a['opponent'],))),
            'Unmatched grids')
    widths, differences = [], []
    counts = ('control', 'gains', 'losses', 'control_caps', key+'_caps', key, 'games')
    for r in rows:
        require(all(type(r[k]) is int and 0 <= r[k] <= r['games'] for k in counts), 'Invalid paired counts')
        delta = r[key] - r['control']
        require(delta == r['gains'] - r['losses'] and 0 <= r['gains'] <= min(r[key], r['games']-r['control'])
                and 0 <= r['losses'] <= min(r['control'], r['games']-r[key])
                and isclose(100*delta/r['games'], r['pp'], abs_tol=1e-9), 'Invalid paired flips')
        differences.append(delta)
        if r['paired95_pp'] is not None:
            lo, hi = r['paired95_pp']
            half = max(r['pp']-lo, hi-r['pp'])
            require(half > 0 and isclose(lo, max(-100., r['pp']-half), abs_tol=1e-9)
                    and isclose(hi, min(100., r['pp']+half), abs_tol=1e-9), 'Asymmetric interval')
            widths.append(half)
    total = {k: a[k]+b[k] for k in counts}
    pp = 100*sum(differences)/total['games']
    half = hypot(*widths)/2
    ci = [max(-100., pp-half), min(100., pp+half)] if len(widths) == 2 else None
    return dict(update=a['update'], seat=a['seat'], opponent=a['opponent'], differences=differences,
                pp=pp, paired95_pp=ci, **total)


def report(data):
    a, b = data['devices']
    require(a['initial'] != b['initial'] and a['archive'] != b['archive']
            and set(a['controls']) == set(b['controls']) == set(FINAL)
            and all(a['controls'][k] != b['controls'][k] for k in FINAL),
            'Repeated parent, archive or control')
    details = [d['detail'] for d in (a, b)]
    key, = set(details[0]['training']) - {'control'}
    require(key in ('high', 'weighted', 'shifted', 'shared', 'without', 'balanced', 'regularized', 'diagonal')
            and all(set(d['training']) == {'control', key} for d in details),
            'Wrong treatment')
    rows = [paired(pair, key) for pair in zip(*(d['rows'] for d in details), strict=True)]
    expected = {(i, seat, op) for i in (16, 40) for seat in ('corp', 'runner')
                for op in (*FINAL, *GROUPS)}
    require(len(rows) == len(expected) and {(r['update'], r['seat'], r['opponent']) for r in rows} == expected,
            'Incomplete paired results')
    for d in details:
        grid = {(r['update'], r['seat'], r['opponent']): r for r in d['rows']}
        for (update, seat, op), row in grid.items():
            if op in GROUPS:
                require(all(row[k] == sum(grid[update, seat, rival][k] for rival in GROUPS[op])
                            for k in ('control', key, 'control_caps', key+'_caps', 'gains', 'losses')),
                        'Grouped counts disagree with opponents')
    for r, ref, x, y in zip(rows, data['summary'], *(d['rows'] for d in details), strict=True):
        require(all(r[k] == ref[k] for k in ('update', 'seat', 'opponent'))
                and ref['by_grid_pp'] == [x['pp'], y['pp']]
                and isclose(r['pp'], ref['mean_pp'], abs_tol=1e-9), 'Wrong paired comparison')
    fields = ('entropy', 'behavior_kl', 'clip_fraction')
    if key in ('balanced', 'regularized', 'diagonal'):
        label = {'balanced': 'seat balance', 'regularized': 'menu cost', 'diagonal': 'interaction'}[key]
        require(all(d['training'][arm][key] is (arm == key) for d in details
                    for arm in ('control', key)), 'Wrong '+label+' contrast')
    if key == 'without':
        require(all(d['training'][arm]['mechanics'] == weight for d in details
                    for arm, weight in (('control', .2), ('without', 0.))), 'Wrong mechanics contrast')
        fields += ('change_loss', 'value_mse')
    metrics = {}
    for arm in ('control', key):
        metrics[arm] = {}
        for period in ('16', '40'):
            epochs = [d['training'][arm]['epoch2'][period] for d in details]
            require(all(type(r['choices']) is int and r['choices'] > 0 for r in epochs), 'Invalid epoch counts')
            n = sum(r['choices'] for r in epochs)
            metrics[arm][period] = dict(choices=n, **{k: sum(r[k]*r['choices'] for r in epochs)/n
                                       for k in fields})
    return dict(treatment=key, paired=rows, epoch2=metrics,
                note='Paired intervals cluster rivals by opening. Conditional on the two fitted pairs. '
                     'No correction for multiple comparisons or claim about unseen training seeds.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('verified', type=Path)
    print(json.dumps(report(json.loads(parser.parse_args().verified.read_bytes())), allow_nan=False))
