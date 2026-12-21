"""E1047. Compare a matched Runner title exchange with the stock field.

Run python -IB bench/neural/context_results.py ATTEMPT [--controller LOG].
Check each terminal tape and both development grids without loading weights.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import re
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_growth import estimate
import context_plan as plan
import context_registration as qualified
import context_schedule as schedule
from curve import family_effects
import curve_results as base
from dual_report import digest, require
from forecast_results import Study, parent_gains
import group_clock
import group_results
import heads_replicates as heads
from index_replicates import fingerprint
from ordered_curve_results import coverage
import queue_context as worker
from scorecard import SIDES
from shared_results import gate_times
from span_results import GROUPS
from tail_results import contrasts
from warm_results import paired_grids
from window_results import terminal


ARMS = ('control', 'context')
GAMES = 432
_coverage = partial(coverage, streamed=True)


def protocol():
    require(all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
            'Missing sealed E1047 inputs')
    require(plan.TARGET.name == group_clock.CONTEXT and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('context-a', 'context-b')
            and plan.TREATMENT == schedule.TREATMENT == {'context-a': 1, 'context-b': 0}
            and plan.SEEDS == schedule.SEEDS == {'context-a': (1571, 1571), 'context-b': (1579, 1579)},
            'Wrong E1047 seeds or arm assignments')
    # Bind each physical slot independently to the expansion qualified in
    # E1042. Within a job the two expansions used the same -0 chance label.
    workloads, registrations = {}, {}
    for grid, job in enumerate(plan.SEEDS):
        require(qualified.LABELS[grid] == job+'-0', 'Changed E1042 deal label')
        for slot in (0, 1):
            key = f'{job}-{slot}'
            arm = 'context' if slot == schedule.TREATMENT[job] else 'control'
            _, registrations[key], *pins = qualified.FIELDS[arm]
            workloads[key] = pins[grid]
    require(plan.WORKLOADS == schedule.WORKLOADS == workloads and len(set(workloads.values())) == 4
            and plan.REGISTRATIONS == schedule.REGISTRATIONS == registrations and len(set(registrations.values())) == 2,
            'Changed E1042 registration or chance schedule')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS, seeds=plan.SEEDS,
                 arms={k: {} for k in base.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def training(files, course, name, lane):
    slot = base.LANES.index(lane)
    key = f'{name}-{slot}'
    seed = plan.SEEDS[name][slot]
    parent = course.parents[name]
    pin = digest(files[lane+'-workload.json'])
    require(pin == schedule.WORKLOADS[key], 'Wrong physical lane workload')

    def check(log, expected):
        require(expected == dict(parent=parent, seed=seed, workload=pin, rate=3e-6, entropy=.003, shared=True)
                and not any('future_labels' in row or 'history' in row or 'forecast' in row.get('ppo', {})
                            for row in log)
                and not any('effective_lr' in row for row in log[:-1]), 'Changed assignment or supervision')
        passes = log[-1]['ordered_ppo']['passes']
        require(len(passes) == 2 and all(type(p['backward']) is int and p['backward'] > 0 for p in passes),
                'Invalid context PPO receipt')

    # Preserve the per-update rate, parent, entropy, AdamW age and weighted
    # second-pass checks. Different legal choices can change batch counts.
    result = group_results.training(files, seed, lane, .003, adapter=course, check=check)
    return dict(result, rate=3e-6, workload=pin, registrations=schedule.REGISTRATIONS[key])


def detail(files, panels, *, slot, course):
    name = worker.CROSSOVER.jobs[slot]
    parent = course.parents[name]
    require((parent['job'], parent['lane'], parent['update'], parent['rate'])
            == ('credit-'+name[-1], slot, 240, 3e-6), 'Wrong E991 parent')
    # Each direct verifier receipt checks the same chance label from update
    # zero. The treatment changes registrations before play, so shuffles,
    # behavior hashes and PPO batches are not expected to match afterwards.
    worker.CROSSOVER.verify_archive(name, files)
    treatment = schedule.TREATMENT[name]
    lanes = dict(control=base.LANES[1-treatment], context=base.LANES[treatment])
    arms = {arm: training(files, course, name, lane) for arm, lane in lanes.items()}
    rows = list(contrasts(panels, lanes['control'], lanes['context']))
    for row in rows:
        row['context'] = row.pop('tail')
        row['context_caps'] = row.pop('tail_caps')
        side, rivals = row['seat'], GROUPS[row['opponent']]

        def scores(label, actor='net'):
            keys = [(actor, r) if side == 'corp' else (r, actor) for r in rivals]
            return [sum(d.winners[k] == side for k in keys) for d in panels[label][1]]

        row['_scores'] = dict(parent=scores('direct'), hard_control=scores('direct', 'hard'),
                              **{k: scores(f"{lane}-{row['update']}") for k, lane in lanes.items()})
    new, old = (panels[f'{lanes[k]}-{plan.ROUNDS}'][1] for k in ('context', 'control'))
    families = {s: {k: family_effects(new, old, s, GROUPS[k]) for k in ('hard', 'transfer')} for s in SIDES}
    return dict(parent=parent, training=arms, rows=rows, families=families,
                gates=gate_times(json.loads(files['study.json'])))


def combine(summary, rows, *, hours=None):
    """Cluster the transfer opponents on the same opening before computing intervals."""
    rivals = len(GROUPS[summary['opponent']])
    scores = [row.pop('_scores') for row in rows]
    for row, grid in zip(rows, scores, strict=True):
        require(row['openings'] == 144 and row['games'] == 144*rivals
                and all(len(values) == 144 for values in grid.values())
                and all(sum(grid[k]) == row[k] for k in ('parent', *ARMS)), 'Unmatched context counts')

    def effect(left, right):
        delta = estimate([[x-y for x, y in zip(grid[left], grid[right], strict=True)] for grid in scores], rivals)
        if right != 'hard_control':
            delta['pp_per_1000_games'] = delta['pp']*1000/(GAMES*summary['update'])
            if hours is not None and summary['update'] == plan.ROUNDS:
                delta['pp_per_mean_gpu_hour'] = delta['pp']/hours
        return delta

    gap = effect('context', 'control')
    require(abs(gap['pp'] - summary['mean_pp']) < 1e-9, 'Unmatched context contrasts')
    summary.update(games=288*rivals, wins={k: sum(sum(grid[k]) for grid in scores) for k in scores[0]},
                   context_minus_control=gap, vs_parent={arm: effect(arm, 'parent') for arm in ARMS},
                   vs_hard_control={arm: effect(arm, 'hard_control') for arm in ARMS})


def summarize(devices, parents):
    for device in devices:
        parent_gains(device)
    runs = [t for d in devices for t in d['training'].values()]
    games = sum(t['games'] for t in runs)
    require(len(runs) == 4 and all(t['games'] == GAMES*plan.ROUNDS and t['updates'] == plan.ROUNDS for t in runs),
            'Incomplete context training')
    require(all(len({d['openings'][lane][k] for d in devices for lane in base.LANES}) == 4
                for k in ('rollout', 'actions', 'behavior')), 'Repeated context opening')
    pooled, summary = paired_grids(devices, plan.SEEDS, parents)
    hours = None
    if pooled is not None:
        elapsed = sum(d['totals']['through_panels_s'] for d in devices)
        hours = pooled['gpu_seconds']/(4*3600)
        pooled.update(through_panels_gpu_seconds=elapsed, through_panels_games_h=games*3600/elapsed,
                      through_panels_voluntary_s=pooled['decisions']/elapsed, mean_gpu_hours_per_learner=hours)
    for total, *rows in zip(summary, *(d['detail']['rows'] for d in devices), strict=True):
        combine(total, rows, hours=hours)
    return dict(devices=devices, pooled=pooled, summary=summary, games=games,
                games_per_arm={str(n): GAMES*n for n in (plan.MID, plan.ROUNDS)},
                note='Runner title exchange minus stock at 3e-6 from matched E991 parents and chance seeds. '
                     'Paired 95% intervals cluster by opening within two fixed development grids and condition '
                     'on the trained policies. Each control contributes once. Summary efficiency uses mean '
                     'training GPU-hours per learner. Per-grid gains use paired GPU-hours. Clocks exclude '
                     'panels and omit restarted runs.')


def report(attempt, controller=None):
    spec = protocol()
    _, course, scripts = plan._sealed(attempt.parent)
    spec = replace(spec, course=course)
    doc, lanes, pins = plan.read_plan(attempt.parent)
    jobs = doc['jobs']
    require(fingerprint([doc, lanes, pins]) == spec.manifest and jobs == plan.jobs()
            and pins[plan.PAST] == plan.PAST_SHA, 'Wrong context jobs or frozen rival')
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    view = SimpleNamespace(SEEDS=plan.SEEDS, SIM=plan.SIM, WORKLOADS=schedule.WORKLOADS,
                           REGISTRATIONS=schedule.REGISTRATIONS,
                           PARENTS={k: p['checkpoint'] for k, p in course.parents.items()})
    devices = [base.device(attempt, j, receipts[j['name']], i, pins, view, spec, grouped=True, matched=True,
                           scripts=scripts, coverage=_coverage, window_check=terminal,
                           detail=partial(detail, slot=i, course=course)) for i, j in enumerate(jobs)]
    return summarize(devices, view.PARENTS)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
