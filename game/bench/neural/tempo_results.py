"""E983. Compare 6e-6 against 3e-6 on two matched Scratch continuations.

Run python -IB bench/neural/tempo_results.py ATTEMPT [--controller LOG].
Validate terminal tapes and development panels without loading model weights.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from math import isfinite
from pathlib import Path
import re
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_gate import _adapt
from circuit_growth import estimate
from curve import family_effects
import curve_results as base
from dual_report import digest, require
from forecast_results import Study, parent_gains
import group_clock
from group_results import METRICS
import heads_replicates as heads
from ordered_curve_results import coverage
import queue_tempo as worker
from scorecard import SIDES
from shared_results import gate_times
from span_results import GROUPS
from tail_results import contrasts
import tempo_plan as plan
from warm_results import paired_curves
from window_results import terminal


RATES = {'base': 3e-6, 'fast': 6e-6}


def protocol():
    require(all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
            'Missing sealed E983 inputs')
    require(plan.TARGET.name == group_clock.TEMPO and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('tempo-a', 'tempo-b')
            and plan.TREATMENT == {'tempo-a': 1, 'tempo-b': 0}
            and plan.SEEDS == {'tempo-a': (1511, 1511), 'tempo-b': (1523, 1523)}
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[name+'-0'] == plan.WORKLOADS[name+'-1'] for name in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2, 'Wrong tempo schedule or arm assignments')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS, seeds=plan.SEEDS,
                 arms={k: {} for k in base.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def _coverage(files, runs):
    # E851's same two-rate kernel and streamed two-pass checks. The seed alone
    # cannot identify the rate on matched forks. Check the lane in training().
    check = _adapt(coverage, 'from stream_epoch import verify', 'from queue_tempo import verify')
    return check(files, runs, streamed=True)


def training(files, course, name, lane, rate):
    """Check every effective step size even when restoring a committed prefix."""
    seed = plan.SEEDS[name][0]
    parent = course.parents[name]
    expected = course.assignment(seed, lane, digest(files[lane+'-workload.json']))
    require(parent['rate'] == RATES['base'] and expected == dict(
        seed=seed, workload=plan.WORKLOADS[name+'-0'], parent=parent, rate=rate, entropy=.003, shared=True),
        'Wrong tempo parent or rate')
    age = parent['adam_steps']
    steps, phases = {'0': age}, {}
    for start, end in ((0, plan.MID), (plan.MID, plan.ROUNDS)):
        metrics = []
        for i in range(start, end):
            log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
            timer = log[-1]
            require(timer.get('warm_rate') == expected and timer.get('effective_lr') == rate
                    and timer.get('effective_entropy') == .003 and timer.get('ppo_no_prefill') is True
                    and not any('future_labels' in r or 'forecast' in r.get('ppo', {}) for r in log)
                    and not any({'warm_rate', 'effective_lr', 'effective_entropy'} & r.keys() for r in log[:-1]),
                    'Changed tempo assignment, rate or supervision')
            passes = timer['ordered_ppo']['passes']
            epoch = log[-2]['ppo']
            require(len(passes) == 2 and all(type(p['backward']) is int and p['backward'] > 0 for p in passes)
                    and epoch['choices'] == log[-4]['decisions'] > 0 and all(isfinite(epoch[k]) for k in METRICS)
                    and epoch['entropy'] >= 0 and 0 <= epoch['clip_fraction'] <= 1, 'Invalid tempo PPO receipt')
            age += sum(p['backward'] for p in passes)
            metrics.append(epoch)
        steps[str(end)] = age
        count = sum(p['choices'] for p in metrics)
        phases[str(end)] = dict(choices=count, **{
            k: sum(p['choices']*p[k] for p in metrics)/count for k in METRICS})
    return dict(lane=lane, seed=seed, rate=rate, adam_steps=steps, epoch2=phases)


def detail(files, panels, *, slot, course):
    name = worker.CROSSOVER.jobs[slot]
    require(files['lane0-workload.json'] == files['lane1-workload.json']
            and digest(files['lane0-workload.json']) == plan.WORKLOADS[name+'-0'], 'Unmatched tempo workloads')
    worker.CROSSOVER.verify_archive(name, files)
    first, second = (json.loads(files[f'{lane}/0000.ready.json']) for lane in base.LANES)
    require(first['shuffle'] == second['shuffle']
            and first['log'][-1]['ordered_ppo'] == second['log'][-1]['ordered_ppo'],
            'Unmatched tempo opening shuffles or PPO batches')
    lanes = dict(base=base.LANES[slot], fast=base.LANES[1-slot])
    arms = {k: training(files, course, name, lane, RATES[k]) for k, lane in lanes.items()}
    rows = list(contrasts(panels, lanes['base'], lanes['fast']))
    for row in rows:
        for key, arm in (('control', 'base'), ('tail', 'fast')):
            row[arm] = row.pop(key)
            row[arm+'_caps'] = row.pop(key+'_caps')
        # Keep all opponents on an opening together until both grids are joined.
        side, rivals = row['seat'], GROUPS[row['opponent']]

        def scores(label, actor='net'):
            keys = [(actor, r) if side == 'corp' else (r, actor) for r in rivals]
            return [sum(d.winners[k] == side for k in keys) for d in panels[label][1]]

        row['_scores'] = dict(parent=scores('direct'), hard_control=scores('direct', 'hard'),
                              **{k: scores(f"{lane}-{row['update']}") for k, lane in lanes.items()})
    new, old = (panels[lanes[k]+'-40'][1] for k in ('fast', 'base'))
    families = {s: {k: family_effects(new, old, s, GROUPS[k]) for k in ('hard', 'transfer')} for s in SIDES}
    return dict(parent=course.parents[name], training=arms, rows=rows, families=families,
                gates=gate_times(json.loads(files['study.json'])))


def combine(summary, paired, *, hours=None):
    """Conditional estimates over paired openings, never independent opponent rows."""
    rivals = len(GROUPS[summary['opponent']])
    scores = [row.pop('_scores') for row in paired]
    for row, grid in zip(paired, scores, strict=True):
        require(row['openings'] == 144 and row['games'] == 144*rivals
                and all(len(values) == 144 for values in grid.values())
                and all(sum(grid[k]) == row[k] for k in ('parent', *RATES)), 'Unmatched tempo counts')

    def effect(left, right):
        delta = estimate([[x-y for x, y in zip(grid[left], grid[right], strict=True)] for grid in scores], rivals)
        if right != 'hard_control':
            delta['pp_per_1000_games'] = delta['pp']*1000/(432*summary['update'])
            if hours is not None and summary['update'] == plan.ROUNDS:
                delta['pp_per_mean_gpu_hour'] = delta['pp']/hours
        return delta

    gap = effect('fast', 'base')
    require(abs(gap['pp'] - summary['mean_pp']) < 1e-9, 'Unmatched tempo contrasts')
    summary.update(games=288*rivals, wins={k: sum(sum(grid[k]) for grid in scores) for k in scores[0]},
                   fast_minus_base=gap, vs_parent={arm: effect(arm, 'parent') for arm in RATES},
                   vs_hard_control={arm: effect(arm, 'hard_control') for arm in RATES})


def summarize(devices, parents):
    for d in devices:
        parent_gains(d)
    runs = [t for d in devices for t in d['training'].values()]
    games = sum(t['games'] for t in runs)
    require(len(runs) == 4 and all(t['games'] == 17280 and t['updates'] == 40 for t in runs),
            'Incomplete tempo training')
    pooled, summary = paired_curves(devices, plan.SEEDS, parents)
    hours = None
    if pooled is not None:
        elapsed = sum(d['totals']['through_panels_s'] for d in devices)
        hours = pooled['gpu_seconds']/(4*3600)
        pooled.update(through_panels_gpu_seconds=elapsed, through_panels_games_h=games*3600/elapsed,
                      through_panels_voluntary_s=pooled['decisions']/elapsed, mean_gpu_hours_per_learner=hours)
    for total, *rows in zip(summary, *(d['detail']['rows'] for d in devices), strict=True):
        combine(total, rows, hours=hours)
    return dict(devices=devices, pooled=pooled, summary=summary, games=games,
                games_per_arm={'16': 6912, '40': 17280},
                note='Fast minus base. Paired 95% intervals cluster by opening within two fixed development '
                     'grids and condition on the trained policies. Each control contributes once. '
                     'Summary efficiency uses mean training GPU-hours per learner across the four learners. '
                     'Per-grid gains use full paired GPU-hours. Exclude panels and omit restarted clocks.')


def report(attempt, controller=None):
    spec = protocol()
    _, course, scripts = plan._sealed(attempt.parent)
    spec = replace(spec, course=course)
    doc, lanes, pins = plan.read_plan(attempt.parent)
    jobs = doc['jobs']
    require(plan.fingerprint([doc, lanes, pins]) == spec.manifest and jobs == plan.jobs()
            and pins[plan.PAST] == plan.PAST_SHA, 'Wrong tempo jobs or frozen rival')
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    view = SimpleNamespace(SEEDS=plan.SEEDS, SIM=plan.SIM, WORKLOADS=plan.WORKLOADS,
                           REGISTRATIONS=plan.REGISTRATIONS,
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
