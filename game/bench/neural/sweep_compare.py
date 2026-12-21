"""E1100. Match verifier throughput by progress within each retained GPU.

Use only after the per-lane proofs and both device clocks pass. Average
the two log rate ratios in each period before estimating uncertainty.
"""
from math import fsum, isclose, isfinite, log

from cache_factorial import CLUSTERS, METRICS, _estimate
from dual_report import require


def _index(device, rows):
    require(len(rows) == 2*CLUSTERS == 14, 'Incomplete verifier comparison')
    pairs, end = [], None
    for j, row in enumerate(rows):
        # Independent expression of the preregistered A and B assignments.
        compact = (j % 4 in (0, 3)) != bool(device)
        require(type(row.get('start')) is int and row['start'] == 16+16*j
                and row.get('compact') is compact, 'Unexpected verifier or round')
        require(all(type(row.get(k)) in (float, int) and isfinite(row[k])
                    for k in ('unix_start', 'seconds', 'interior_s'))
                and 0 < row['interior_s'] < row['seconds']
                and (end is None or isclose(row['unix_start'], end, rel_tol=0, abs_tol=2e-6)),
                'Interrupted verifier clock')
        end = row['unix_start']+row['seconds']
        require(all(type(row.get(k)) is int for k in ('games', 'decisions', 'interior_games',
                    'interior_decisions', 'repairs', 'joined')) and row['games'] == 32*432
                and row['interior_games'] == 28*432 and 0 < row['interior_decisions'] < row['decisions']
                and 0 <= row['repairs'] <= 32 and row['joined'] == 32-row['repairs'],
                'Wrong game, choice or repair count')
        if j % 2 == 0:
            pairs.append({})
        pairs[-1]['compact' if compact else 'standard'] = row
    return pairs


def _rates(rows):
    totals = {k: sum(r[k] for r in rows) for k in ('games', 'decisions', 'interior_games',
              'interior_decisions', 'repairs', 'joined')}
    for prefix, duration in (('', 'seconds'), ('interior_', 'interior_s')):
        seconds = fsum(r[duration] for r in rows)
        totals[duration] = seconds
        totals[prefix+'games_h'] = totals[prefix+'games']*3600/seconds
        totals[prefix+'voluntary_s'] = totals[prefix+'decisions']/seconds
    return totals


def _summary(groups):
    cells = {mode: _rates([p[mode] for group in groups for p in group])
             for mode in ('standard', 'compact')}
    effects = {k: [] for k in METRICS}
    for pairs in zip(*groups, strict=True):
        rates = [(_rates([p['compact']]), _rates([p['standard']])) for p in pairs]
        for k in effects:
            effects[k].append(fsum(log(a[k]/b[k]) for a, b in rates)/len(groups))
    return dict(cells=cells, effects={k: _estimate(rows) for k, rows in effects.items()})


def compare(blocks):
    require(len(blocks) == 2, 'Both uninterrupted clocks required')
    groups = [_index(i, rows) for i, rows in enumerate(blocks)]
    return dict(devices=[_summary([g]) for g in groups], pooled=_summary(groups),
                cluster_starts=list(range(16, 240, 32)),
                note='Compact versus standard with ordinary staging. Both modes verify every game. '
                     'Rates pool GPU seconds. Seven paired periods each average two device log ratios. '
                     'Interior removes one round at each end per 16-round block. Count all repairs. '
                     'Approximate paired t intervals are descriptive under fixed order and shared host load. '
                     'Assignments vary within each policy. Do not attribute playing strength to either mode.')
