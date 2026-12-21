"""E1031. Paired 2 x 2 analysis of verified E1027 training clocks.

Consume the uninterrupted save blocks from cache_gate.score_blocks in
device order. Equal games per block let game rates measure timing. Choice
rates also reflect differences in work across the distinct trajectories.
No worker dependency, archive reads or model loads.
"""
from math import exp, expm1, fsum, isclose, isfinite, log, sqrt
from statistics import fmean, stdev

from dual_report import require


CELLS = ('control', 'cache', 'compact', 'both')
METRICS = ('games_h', 'voluntary_s', 'interior_games_h', 'interior_voluntary_s')
CLUSTERS = 7
T975_DF6 = 2.4469118511449692


def _index(device, blocks):
    """Independently check both assignments and all consecutive save intervals."""
    require(len(blocks) == 4*CLUSTERS, 'Expected 28 measured blocks per GPU')
    indexed = []
    end = None
    for j, row in enumerate(blocks):
        # Cache switches within pairs. The verifier switches between
        # pairs and reverses first position in each successive quartet.
        cache = (j % 4 in (1, 2)) != bool(device)
        compact = (j % 8 in (2, 3, 4, 5)) != bool(device)
        require(type(row.get('start')) is int and row['start'] == 16+8*j
                and row.get('cache') is cache and row.get('compact') is compact,
                'Wrong factorial assignment, device or progress')
        require(all(type(row.get(key)) in (float, int) and isfinite(row[key])
                    for key in ('unix_start', 'seconds', 'interior_s'))
                and 0 < row['interior_s'] < row['seconds']
                and (end is None or isclose(row['unix_start'], end, abs_tol=2e-6, rel_tol=0)),
                'Invalid or interrupted factorial clock')
        end = row['unix_start'] + row['seconds']
        require(all(type(row.get(key)) is int for key in ('decisions', 'interior_decisions', 'repairs', 'joined'))
                and 0 < row['interior_decisions'] < row['decisions']
                and 0 <= row['repairs'] <= 16 and row['joined'] == 16-row['repairs'],
                'Missing verified choices or repair accounting')
        if not j % 4:
            indexed.append({})
        indexed[-1][CELLS[cache+2*compact]] = row
    require(all(len(q) == 4 for q in indexed), 'Incomplete factorial quartet')
    return indexed


def _rates(rows):
    """Pool work and GPU seconds before dividing. Retain all correction costs."""
    n = len(rows)
    seconds = fsum(r['seconds'] for r in rows)
    interior = fsum(r['interior_s'] for r in rows)
    decisions = sum(r['decisions'] for r in rows)
    inside = sum(r['interior_decisions'] for r in rows)
    # circuit_activity._blocks removes one two-learner round at each end.
    games, trimmed = n*16*432, n*12*432
    return dict(blocks=n, seconds=seconds, games=games, decisions=decisions,
                games_h=games*3600/seconds, voluntary_s=decisions/seconds,
                interior_s=interior, interior_games=trimmed, interior_decisions=inside,
                interior_games_h=trimmed*3600/interior, interior_voluntary_s=inside/interior,
                repaired_updates=sum(r['repairs'] for r in rows), joined_updates=sum(r['joined'] for r in rows))


def _contrasts(quartet, metric):
    a, b, c, d = (quartet[key][metric] for key in CELLS)
    # The first two differences each compare adjacent blocks at a
    # fixed verifier. The next two keep the builder fixed instead.
    cache0, cache1 = log(b/a), log(d/c)
    compact0, compact1 = log(c/a), log(d/b)
    return dict(cache_standard_verifier=cache0, cache_compact_verifier=cache1,
                compact_standard_builder=compact0, compact_cached_builder=compact1,
                cache=(cache0+cache1)/2, compact=(compact0+compact1)/2,
                interaction=cache1-cache0, both_vs_control=log(d/a))


def _estimate(values):
    """One paired log effect per four-block period, including both slots if pooled."""
    center = fmean(values)
    margin = T975_DF6*stdev(values)/sqrt(CLUSTERS)
    leave_one_out = [(fsum(values)-x)/(CLUSTERS-1) for x in values]

    def pct(x):
        return 100*expm1(x)

    return dict(ratio=exp(center), gain_pct=pct(center),
                paired95_pct=[pct(center-margin), pct(center+margin)],
                leave_one_out_pct=[pct(min(leave_one_out)), pct(max(leave_one_out))],
                cluster_pct=list(map(pct, values)))


def _summary(devices):
    cells = {key: _rates([q[key] for device in devices for q in device]) for key in CELLS}
    contrasts = {}
    for device in devices:
        for i, quartet in enumerate(device):
            rates = {k: _rates([v]) for k, v in quartet.items()}
            for metric in METRICS:
                for term, value in _contrasts(rates, metric).items():
                    values = contrasts.setdefault(term, {}).setdefault(metric, [0.]*CLUSTERS)
                    values[i] += value/len(devices)
    effects = {term: {metric: _estimate(values) for metric, values in rows.items()}
               for term, rows in contrasts.items()}
    return dict(cells=cells, effects=effects)


def report(groups):
    """Return both observed rates and matched changes. Call only after clock verification."""
    require(len(groups) == 2, 'Both uninterrupted GPU clocks required')
    indexed = [_index(slot, group) for slot, group in enumerate(groups)]
    return dict(devices=[_summary([d]) for d in indexed], pooled=_summary(indexed),
                cluster_starts=list(range(16, 240, 32)),
                note='Cells pool work per GPU second. Paired effects use geometric mean rate ratios '
                     'within four-block periods. Main effects weight both levels of the other factor '
                     'equally. Interaction divides the cache ratio under the compact verifier by the '
                     'cache ratio under the standard verifier. Interior drops one round at each edge. '
                     'Approximate t intervals use seven log contrasts paired by progress, averaging '
                     'devices within period. Periods need not coincide in wall time. Shared load, '
                     'fixed order and serial drift can invalidate independence. Treat intervals and '
                     'leave-one-period-out ranges as descriptive, with no playing-strength inference.')
