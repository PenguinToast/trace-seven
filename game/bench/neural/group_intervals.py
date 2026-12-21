"""Combine paired opening intervals on independent two-parent grids.

Read only the verified operator JSON, never a worker checkpoint.
Pass one *.verified.json for its treatment contrast. Pass multiple E770,
E786, E803 or E815 reports to measure ordinary training against its parents.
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


def half_width(pp, interval):
    # A reported endpoint may have been clipped to the feasible range.
    lo, hi = interval
    half = max(pp-lo, hi-pp)
    require(half > 0 and isclose(lo, max(-100., pp-half), abs_tol=1e-9)
            and isclose(hi, min(100., pp+half), abs_tol=1e-9), 'Asymmetric interval')
    return half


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
            widths.append(half_width(r['pp'], r['paired95_pp']))
    total = {k: a[k]+b[k] for k in counts}
    pp = 100*sum(differences)/total['games']
    half = hypot(*widths)/2
    ci = [max(-100., pp-half), min(100., pp+half)] if len(widths) == 2 else None
    return dict(update=a['update'], seat=a['seat'], opponent=a['opponent'], differences=differences,
                pp=pp, paired95_pp=ci, **total)


def _forecast(data):
    # Keep the published E907 evidence immutable. Reuse the pooled estimator
    # after authenticating the reversed assignments and naming the reference.
    from forecast_plan import SEEDS
    devices = []
    for slot, (device, job) in enumerate(zip(data['devices'], SEEDS, strict=True)):
        detail = device['detail']
        arms = detail['training']
        require(device['job'] == job and device['slot'] == slot and set(arms) == {'probe', 'shared'}
                and all(arms[k]['lane'] == f'lane{i}' and arms[k]['seed'] == SEEDS[job][i]
                        for i, k in ((slot, 'probe'), (1-slot, 'shared'))), 'Wrong forecast contrast')
        rows = []
        for row in detail['rows']:
            require('control' not in row and 'control_caps' not in row, 'Unexpected control')
            copy = dict(row)
            for suffix in ('', '_caps'):
                copy['control'+suffix] = copy.pop('probe'+suffix)
            rows.append(copy)
        normalized = dict(training=dict(control=arms['probe'], shared=arms['shared']), rows=rows)
        devices.append(dict(device, detail=normalized))
    result = report(dict(data, devices=devices))
    result['epoch2']['probe'] = result['epoch2'].pop('control')
    result['reference'] = 'probe'
    for row in result['paired']:
        for suffix in ('', '_caps'):
            row['probe'+suffix] = row.pop('control'+suffix)
    return result


def report(data):
    if 'probe' in data['devices'][0]['detail']['training']:
        return _forecast(data)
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


def ordinary_progress(studies):
    """Pool only the mirrored ordinary lanes of the E475 short continuation trials."""
    parents, seeds, controls, rows = {}, [], set(), {}
    for study in studies:
        require(report(study)['treatment'] in ('without', 'balanced', 'regularized', 'diagonal'),
                'Expected an E475 shared PPO continuation')
        for i, d in enumerate(study['devices']):
            parent = d['detail']['parent']
            require(d['slot'] == i and d['initial'] == parent['checkpoint']
                    and parents.setdefault(i, parent) == parent, 'Different starting policy')
            seed = d['seeds'][0]
            require(d['seeds'] == [seed, seed] and seed not in seeds
                    and not controls.intersection(d['controls'].values()), 'Repeated seed or evaluation grid')
            seeds.append(seed)
            controls.update(d['controls'].values())
            # The ordinary arm switches lanes on the second GPU. Cross-check it
            # against the independently reconstructed treatment contrast.
            proof = {(r['seat'], r['opponent'], r['update']): r for r in d['detail']['rows']}
            for r in d['rows']:
                if r['lane'] != f'lane{i}':
                    continue
                key = r['seat'], r['opponent']
                require(r['seed'] == seed and 0 <= r['direct'] <= r['games'], 'Invalid starting result')
                for age in (16, 40):
                    ref = proof.pop((*key, age), None)
                    require(ref and r['at'+str(age)] == ref['control'] and r['games'] == ref['games'],
                            'Ordinary lane disagrees with comparison')
                rows.setdefault(key, []).append(r)
            require(not proof, 'Missing ordinary result')

    pooled = []
    for (seat, rival), grid in rows.items():
        games = sum(r['games'] for r in grid)
        wins = {k: sum(r[k] for r in grid) for k in ('direct', 'at16', 'at40')}
        deltas, widths = [], []
        for r in grid:
            diff = r['at40']-r['direct']
            deltas.append(diff)
            score = r['from_direct_40']
            pp = 100*diff/r['games']
            require(isclose(score['pp'], pp, abs_tol=1e-9), 'Wrong paired direction')
            if score['paired95_pp'] is not None:
                widths.append(half_width(pp, score['paired95_pp']))
        pp = 100*sum(deltas)/games
        half = hypot(*widths)/len(grid)
        ci = [max(-100., pp-half), min(100., pp+half)] if len(widths) == len(grid) else None
        pooled.append(dict(seat=seat, opponent=rival, games=games, **wins,
                           differences=deltas, pp=pp, paired95_pp=ci))
    return dict(seeds=seeds, ordinary=pooled,
                note='Update 40 minus starting policy. Deltas follow seed order, alternating parents. '
                     'Paired intervals condition on these fits and independent development grids.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('verified', type=Path, nargs='+')
    studies = [json.loads(path.read_bytes()) for path in parser.parse_args().verified]
    result = report(studies[0]) if len(studies) == 1 else ordinary_progress(studies)
    print(json.dumps(result, allow_nan=False))
