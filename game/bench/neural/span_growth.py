"""Paired learning curves for E542 or E712 on two development grids and four Scratch continuations.

From game/ run python -IB bench/neural/span_growth.py ATTEMPT [--controller LOG] [--range].
The result includes span_results' verified report. No weights or games are loaded for play.
"""
import argparse
from collections import defaultdict
from functools import partial
import json
import math
from pathlib import Path
from statistics import variance
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from scorecard import SIDES, Z
import span_results as span


def counts(panels, side, rivals, lanes, *, study=span):
    """One row per opening. The parent and control are played just once."""
    def wins(panel, index, pilot='net'):
        deal = panels[panel][1][index]
        return sum(deal.winners[(pilot, r) if side == 'corp' else (r, pilot)] == side for r in rivals)

    return [(wins('direct', i), sum(wins(f'{lane}-{study.MID}', i) for lane in lanes),
             sum(wins(f'{lane}-{study.ROUNDS}', i) for lane in lanes), wins('direct', i, 'hard'))
            for i in range(len(panels['direct'][1]))]


def changes(row, lanes):
    parent, mid, end, hard = row
    early, late = mid - lanes*parent, end - mid
    return dict(early=early, late=late, full=early+late, late_minus_early=late-early,
                vs_hard_control=end-lanes*hard)


def paired(grids, rivals, lanes=2, *, study=span):
    """Average siblings and rivals before estimating variance within each fixed parent."""
    n = len(grids[0])
    require(n > 1 and all(len(g) == n for g in grids), 'Unbalanced development grids')
    scale = 100 / (lanes * rivals)
    openings = n * len(grids)
    totals = list(map(sum, zip(*(r for g in grids for r in g), strict=True)))
    estimates = {}
    for key, delta in changes(totals, lanes).items():
        # Estimate the paired second difference directly, keeping the covariance
        # of the two increments from using the same midpoint and opening.
        variances = [variance(changes(r, lanes)[key] for r in g) for g in grids]
        pp = scale*delta/openings
        bound = 200 if key == 'late_minus_early' else 100
        half = Z*scale*math.sqrt(sum(variances)/n) / len(grids)
        estimates[key] = dict(pp=pp, paired95_pp=[max(-bound, pp-half), min(bound, pp+half)]
                              if all(variances) else None)
    return dict(openings=openings, baseline_games=openings*rivals, child_games=openings*rivals*lanes,
                wins=dict(zip(('direct', f'at{study.MID}', f'at{study.ROUNDS}', 'hard_control'), totals, strict=True)),
                **estimates)


def sensitivity(grids, keys, rivals):
    """Omit the entire group across both grids, including all lists sharing an identity."""
    groups = defaultdict(list)
    for grid in grids:
        for k, row in zip(keys, grid, strict=True):
            groups[k].append(row)
    totals = list(map(sum, zip(*(r for g in grids for r in g), strict=True)))
    overall = changes(totals, 2)
    result = {}
    for key, rows in sorted(groups.items()):
        n = len(rows)
        rest = len(grids)*len(keys) - n
        values = changes(list(map(sum, zip(*rows, strict=True))), 2)
        result[key] = dict(openings=n, pp={k: 100*v/(2*rivals*n) for k, v in values.items()},
                           omit_pp={k: 100*(overall[k]-v)/(2*rivals*rest)
                                    for k, v in values.items()} if rest else None)
    return result


def growth(result, panels, midpoints, *, study=span, seeds_by_job=None):
    """Evaluate development panels after all archive, grid and within-grid checks."""
    if seeds_by_job is None:
        seeds_by_job = study.SEEDS
    require(set(panels) == set(seeds_by_job), 'Missing parent')
    a, b = [panels[k]['direct'][1] for k in seeds_by_job]
    require(len(a) == len(b) == 144 and all((x.labels, x.lists, x.identities) ==
            (y.labels, y.lists, y.identities) for x, y in zip(a, b)), 'Changed registered lineup')
    games = dict(early=432*study.MID, late=432*(study.ROUNDS-study.MID), full=432*study.ROUNDS)
    hours = None
    if result['pooled'] is not None:
        # Both learners share a GPU. Use the later save for the midpoint
        # boundary. Include process startup and shutdown in the full duration.
        early = sum(midpoints[k] for k in seeds_by_job)/(4*3600)
        full = result['pooled']['gpu_seconds']/(4*3600)
        require(0 < early < full, 'Invalid midpoint clock')
        hours = dict(early=early, late=full-early, full=full)
    rows = []
    for summary in result['summary']:
        side, group = summary['seat'], summary['opponent']
        rivals = study.GROUPS[group]
        m = len(rivals)
        grids, parents, seeds = [], {}, {}
        for job, pair in seeds_by_job.items():
            grid = counts(panels[job], side, rivals, study.base.LANES, study=study)
            grids.append(grid)
            parents[job] = paired([grid], m, study=study)
            for lane, seed in zip(study.base.LANES, pair, strict=True):
                single = counts(panels[job], side, rivals, [lane], study=study)
                seeds[str(seed)] = paired([single], m, lanes=1, study=study)
        stats = paired(grids, m, study=study)
        require(stats['child_games'] == summary['games'] and all(
            v*(2 if k in ('direct', 'hard_control') else 1) == summary[k]
            for k, v in stats['wins'].items()), 'Inconsistent paired counts')
        for k in games:
            estimate = stats[k]
            estimate['pp_per_10k_games'] = estimate['pp']*10000/games[k]
            estimate['pp_per_gpu_hour'] = estimate['pp']/hours[k] if hours else None
        pos = SIDES.index(side)
        effects = {role: {field: sensitivity(grids, [getattr(d, field)[i] for d in a], m)
                          for field in ('families', 'identities')}
                   for role, i in [('own', pos), ('opposing', 1-pos)]}
        rows.append(dict(seat=side, opponent=group, by_parent=parents, by_seed=seeds,
                         sensitivity=effects, **stats))
    # Variant labels identify registrations. Identities can recur in multiple families.
    lineup = {d.labels[i]: dict(family=d.families[i], identity=d.identities[i], registration=d.lists[i])
              for d in a for i in (0, 1)}
    return dict(rows=rows, lineup=lineup, games_per_child=games, gpu_hours_per_child=hours,
                note=f'Early and late gains compare updates 0 to {study.MID} and {study.MID} to {study.ROUNDS}. '
                     'Each sibling and '
                     'opponent group shares openings. The parent and Hard control use baseline_games '
                     'each. Each child age uses child_games. Nominal paired 95% intervals assume '
                     'independent openings within fixed grids, conditional on these fits and lineups. '
                     'No interval if any grid has zero spread. No multiplicity adjustment. '
                     'Omissions are descriptive. GPU time excludes evaluation and is omitted on restart.'
                     + (' Late minus early compares raw gains over unequal game budgets. Use the '
                        'normalized rates for learning speed.' if study.MID*2 != study.ROUNDS else ''))


def report(attempt, controller=None, *, wider=False):
    if wider:
        import range_plan as plan
        import range_results as reader
        study = reader.RANGE
    else:
        import span_plan as plan
        reader, study = span, span.SPAN
    panels_by_job, midpoints = {}, {}

    def capture(files, panels, *, name):
        details = span.detail(files, panels, name=name, study=study)
        panels_by_job[name] = panels
        midpoints[name] = max(json.loads(files[f'{lane}/{span.MID-1:04d}.ready.json'])['wall_s']
                              for lane in span.base.LANES)
        return details

    spec = reader.protocol()
    jobs, pins = span.heads.plan(attempt.parent, study=spec)
    require(all(pins[j['args'][7]] == span.PAST_SHA for j in jobs), 'Wrong frozen Past reference')
    receipts = span.heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    result = span.summarize([
        span.base.device(attempt, j, receipts[j['name']], i, pins, plan, spec, scripts=plan.SCRIPTS,
                         coverage=partial(span.coverage, rounds=span.ROUNDS), window_check=reader.terminal,
                         detail=partial(capture, name=j['name'])) for i, j in enumerate(jobs)], study=study)
    return dict(result, growth=growth(result, panels_by_job, midpoints, seeds_by_job=study.seeds))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    parser.add_argument('--range', action='store_true', help='Verify E712 parents, registries and reporting grids')
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller, wider=args.range), allow_nan=False))
