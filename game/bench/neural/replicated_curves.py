"""E473. Recheck the six independent development grids and paired Scratch changes.

From game/: python -IB bench/neural/replicated_curves.py [--root .neural]
Read all three studies through their original verifiers, including the
sparse E449 commitment checks. No model or optimizer deserialization.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import require
import ordered_curve_results
from scorecard import FINAL, SIDES
import window_results


STUDIES = {'cloud-curve-e398': curve_results, 'cloud-ordered-curve-e428': ordered_curve_results,
           'cloud-window-e449': window_results}
GROUPS = {**{opp: (opp,) for opp in FINAL}, 'medium+guarded': ('medium', 'guarded')}
FIELDS = ('games', 'control', 'direct', 'at16', 'at40', 'gains', 'losses')


def tally(panels, lane, seat, opponents):
    """Late flips are paired by deal AND rival. A win swap counts as two flips."""
    total, families = Counter(), {}
    direct, mid, end = (panels[k][1] for k in ('direct', lane+'-16', lane+'-40'))
    for a, b, c in zip(direct, mid, end, strict=True):
        require(a.families == b.families == c.families and not (a.capped or b.capped or c.capped),
                'Changed family or capped decision')
        family = families.setdefault(a.families[SIDES.index(seat)], Counter())
        for rival in opponents:
            def key(pilot):
                return (pilot, rival) if seat == 'corp' else (rival, pilot)
            start, before, after = [int(d.winners[key('net')] == seat) for d in (a, b, c)]
            control = int(a.winners[key('hard')] == seat)
            values = dict(games=1, control=control, direct=start, at16=before, at40=after,
                          gains=int(after > before), losses=int(before > after))
            total.update(values)
            family.update(values)
    return dict(total, families=families)


def extract(files, panels):
    """Called by the campaign verifier, which checks both matched lineups and frozen controls."""
    return {seat: {opp: [tally(panels, lane, seat, rivals) for lane in curve_results.LANES]
                   for opp, rivals in GROUPS.items()} for seat in SIDES}


def aggregate(rows):
    require(rows and len({r['games'] for r in rows}) == 1 and all(
        r['games'] > 0 and r['at40']-r['at16'] == r['gains']-r['losses'] for r in rows),
        'Incomplete or unbalanced tally')
    counts = {k: sum(r[k] for r in rows) for k in FIELDS}
    n = counts['games']
    return dict(counts, late_pp=100*(counts['at40']-counts['at16'])/n,
                vs_control_pp=100*(counts['at40']-counts['control'])/n)


def combine(devices, seat, opponent):
    grids, learners, families = [], {}, {}
    for d in devices:
        pair = d['detail'][seat][opponent]
        require(pair[0]['control'] == pair[1]['control'] and pair[0]['direct'] == pair[1]['direct'],
                'Changed common reference')
        grid = aggregate(pair)
        grids.append(grid)
        for seed, row in zip(d['seeds'], pair, strict=True):
            ref, = [r for r in d['rows'] if (r['seed'], r['seat'], r['opponent']) == (seed, seat, opponent)]
            require(seed not in learners and all(row[k] == ref[k] for k in ('games', 'direct', 'at16', 'at40')),
                    'Repeated learner or changed scored outcomes')
            learners[seed] = aggregate([row])
            for family, count in row['families'].items():
                families.setdefault(family, []).append(count)
    require(len(families) == 12 and all(len(r) == len(learners) for r in families.values()),
            'Changed own families')
    return dict(total=aggregate(grids), by_grid={d['job']: g for d, g in zip(devices, grids, strict=True)},
                by_seed=learners, by_own_family={k: aggregate(v) for k, v in sorted(families.items())})


def report(root):
    devices, clocks = [], {}
    for name, verifier in STUDIES.items():
        attempt, = (root/name).glob('attempt-*')
        result = verifier.report(attempt, detail=extract)
        devices.extend(result['devices'])
        clocks[name] = result['pooled']
    require(len(devices) == 6 and len({d['initial'] for d in devices}) == 1
            and all(len({d['controls'][opp] for d in devices}) == 6 for opp in FINAL)
            and len({p for d in devices for key in ('midpoints', 'endpoints') for p in d[key].values()}) == 24,
            'Missing grid, changed transfer or repeated reference')
    return dict(clocks=clocks, archives={d['job']: d['archive'] for d in devices},
                seats={s: {o: combine(devices, s, o) for o in GROUPS} for s in SIDES},
                note='Six development grids. Both learners on a grid reuse the same transfer and controls. '
                     'Control and direct counts are repeated twice for equal denominators. '
                     'Gains and losses compare updates 16 and 40. Grid variation is descriptive.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path('.neural'))
    print(json.dumps(report(parser.parse_args().root), allow_nan=False))
