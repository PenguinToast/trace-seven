"""Paired rotating minus fixed intervals for the verified E541 development grids.

From game/ run python -IB bench/neural/peer_intervals.py PATH/peer.combined.json.
Use peer_results.py --other to regenerate the input from terminal archives.
"""
import argparse
import json
from math import hypot, isclose
from pathlib import Path
from statistics import mean, stdev
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from peer_results import league, summarize
from scorecard import SIDES, TRANSFER


def intervals(rows):
    """Separate paired opening uncertainty from variation between the four fits."""
    require(len(rows) == 4, 'Expected four paired development grids')
    values = [r['pp'] for r in rows]
    center = mean(values)
    widths = []
    for r in rows:
        delta = r['rotating'] - r['fixed']
        require(r['openings'] == 144 and r['games'] == 144 * (len(TRANSFER) if r['opponent'] == 'transfer' else 1)
                and delta == r['gains'] - r['losses'] and isclose(r['pp'], 100*delta/r['games'], abs_tol=1e-10),
                'Changed paired wins or opening counts')
        # scorecard.paired uses the same normal critical value in every grid.
        # Preserve its clustering over opponents. At a boundary the longer
        # side gives the original half width before clipping.
        if r['paired95_pp'] is not None:
            lo, hi = r['paired95_pp']
            width = max(r['pp'] - lo, hi - r['pp'])
            require(width > 0 and isclose(lo, max(-100., r['pp']-width), abs_tol=1e-10)
                    and isclose(hi, min(100., r['pp']+width), abs_tol=1e-10), 'Invalid paired interval')
            widths.append(width)

    # Equal grid sizes. For independent deal draws add the four variances
    # before dividing by 4^2. Retain curve.difference's zero-spread safeguard.
    def bounds(half):
        return [max(-100., center-half), min(100., center+half)] if half else None

    return dict(pp=center, by_grid_pp=values,
                openings95_pp=bounds(hypot(*widths)/4) if len(widths) == 4 else None,
                grid_t95_pp=bounds(3.182446305284263 * stdev(values)/2),
                omit_grid_pp=[mean(values[:i]+values[i+1:]) for i in range(4)])


def report(combined):
    devices = [dict(d, seeds=tuple(d['seeds'])) for d in combined['devices']]
    require(combined['balanced'] is True and summarize(devices, ('ab', 'cd'))['summary'] == combined['summary'],
            'Need the complete balanced peer report')
    rows = []
    for update in (16, 40):
        for seat in SIDES:
            for opponent in ('transfer', 'hard'):
                key = dict(update=update, seat=seat, opponent=opponent)
                grids = []
                for device in devices:
                    row, = (r for r in device['detail']['rows'] if key.items() <= r.items())
                    grids.append(row)
                rows.append(dict(**key, **intervals(grids)))
    return dict(seeds=league.SEEDS, rows=rows,
                note='Rotating minus fixed, percentage points. Opening intervals condition on these four pairs '
                     'and assume independent deal draws. Transfer clusters all three rivals per opening. '
                     'The exploratory t interval treats the four grid differences as independent normal draws. '
                     'Each grid combines training seed, fixed peer and evaluation deals. All share one parent. '
                     'Omitting a grid breaks exposure balance. Ages reuse openings. No multiplicity adjustment.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('combined', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(json.loads(args.combined.read_bytes())), allow_nan=False, indent=2))
