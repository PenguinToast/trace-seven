"""E1010. Matched historical replay versus a zero-weight control at 3e-6.

Run python -IB bench/neural/anchor_results.py ATTEMPT [--controller LOG].
Verify all terminal receipts and development panels without loading weights.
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
import anchor_plan as plan
import anchor_rule as rule
from circuit_growth import estimate
from curve import family_effects
import curve_results as base
from dual_report import digest, require
from forecast_results import Study, parent_gains
import group_clock
import heads_replicates as heads
from index_replicates import fingerprint
import queue_anchor as worker
from scorecard import SIDES
from shared_results import gate_times
from span_results import GROUPS
from span_window import _bind
from tail_results import contrasts
import tempo_results as paired
from warm_results import paired_curves
from window_results import terminal


ARMS = ('base', 'replay')
GAMES = 432
# Preserve E983's full ordered encoder coverage, credit, AdamW age and PPO
# diagnostics. The verified coefficient now identifies the treatment.
_coverage = paired._coverage
_training = _bind(paired.training, plan=plan, RATES=dict(base=rule.BASE))


def protocol():
    require(all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
            'Missing sealed E1010 inputs')
    require(plan.TARGET.name == group_clock.ANCHOR and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('anchor-a', 'anchor-b')
            and plan.TREATMENT == {'anchor-a': 1, 'anchor-b': 0}
            and plan.SEEDS == {'anchor-a': (1531, 1531), 'anchor-b': (1543, 1543)}
            and rule.BASE == 3e-6 and rule.BETA == .03
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[name+'-0'] == plan.WORKLOADS[name+'-1'] for name in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2, 'Wrong replay schedule or assignments')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS, seeds=plan.SEEDS,
                 arms={k: {} for k in base.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def training(files, course, name, lane):
    """Summarize stored bytes per snapshot and KL per real gradient refresh."""
    slot = base.LANES.index(lane)
    result = _training(files, course, name, lane, rule.BASE)
    history = {}
    for start, end in ((0, plan.MID), (plan.MID, plan.ROUNDS)):
        sizes, costs = [], []
        blocks = 0
        for i in range(start, end):
            log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
            require(not any('history' in r for r in log[:-1]), 'Duplicate replay evidence')
            entry = rule.check_history(log[-1], name, slot, i)
            sizes.append(entry['size'])
            for epoch in entry['passes']:
                blocks += epoch['blocks']
                costs.extend(epoch['costs'])
        history[str(end)] = dict(first_update=start+1, snapshots=len(sizes), last_bytes=sizes[-1],
                                 peak_bytes=max(sizes), mean_bytes=sum(sizes)/len(sizes),
                                 blocks=blocks, refreshes=len(costs), mean_kl=sum(costs)/len(costs),
                                 max_kl=max(costs))
    return dict(result, beta=rule.coefficient(name, slot), history=history)


def detail(files, panels, *, slot, course):
    name = worker.CROSSOVER.jobs[slot]
    require(files['lane0-workload.json'] == files['lane1-workload.json']
            and digest(files['lane0-workload.json']) == plan.WORKLOADS[name+'-0'], 'Unmatched replay workloads')
    # Includes the previous checkpoint hash and final TS verdict for every
    # generation, even if the actual intermediate weight was retired.
    worker.CROSSOVER.verify_archive(name, files)
    first, second = (json.loads(files[f'{lane}/0000.ready.json']) for lane in base.LANES)
    a, b = (r['log'][-1] for r in (first, second))
    require(first['shuffle'] == second['shuffle'] and a['ordered_ppo'] == b['ordered_ppo']
            and all(a['history'][k] == b['history'][k] for k in ('sha256', 'size', 'parent', 'verdict')),
            'Unmatched opening shuffles, PPO batches or historical contexts')
    treatment = plan.TREATMENT[name]
    lanes = dict(base=base.LANES[1-treatment], replay=base.LANES[treatment])
    arms = {key: training(files, course, name, lane) for key, lane in lanes.items()}
    require(arms['base']['beta'] == 0. and arms['replay']['beta'] == rule.BETA, 'Swapped replay treatment')
    rows = list(contrasts(panels, lanes['base'], lanes['replay']))
    for row in rows:
        for key, arm in zip(('control', 'tail'), ARMS, strict=True):
            row[arm] = row.pop(key)
            row[arm+'_caps'] = row.pop(key+'_caps')
        side, rivals = row['seat'], GROUPS[row['opponent']]

        def scores(label, actor='net'):
            keys = [(actor, r) if side == 'corp' else (r, actor) for r in rivals]
            return [sum(d.winners[k] == side for k in keys) for d in panels[label][1]]

        row['_scores'] = dict(parent=scores('direct'), hard_control=scores('direct', 'hard'),
                              **{k: scores(f"{lane}-{row['update']}") for k, lane in lanes.items()})
    new, old = (panels[f'{lanes[k]}-{plan.ROUNDS}'][1] for k in ('replay', 'base'))
    families = {s: {k: family_effects(new, old, s, GROUPS[k]) for k in ('hard', 'transfer')} for s in SIDES}
    return dict(parent=course.parents[name], training=arms, rows=rows, families=families,
                gates=gate_times(json.loads(files['study.json'])))


def combine(summary, rows, *, hours=None):
    """Keep all opponents on each opening together across both trained arms."""
    rivals = len(GROUPS[summary['opponent']])
    scores = [row.pop('_scores') for row in rows]
    for row, grid in zip(rows, scores, strict=True):
        require(row['openings'] == 144 and row['games'] == 144*rivals
                and all(len(values) == 144 for values in grid.values())
                and all(sum(grid[k]) == row[k] for k in ('parent', *ARMS)), 'Unmatched replay counts')

    def effect(left, right):
        delta = estimate([[x-y for x, y in zip(grid[left], grid[right], strict=True)] for grid in scores], rivals)
        if right != 'hard_control':
            delta['pp_per_1000_games'] = delta['pp']*1000/(GAMES*summary['update'])
            if hours is not None and summary['update'] == plan.ROUNDS:
                delta['pp_per_mean_gpu_hour'] = delta['pp']/hours
        return delta

    gap = effect('replay', 'base')
    require(abs(gap['pp'] - summary['mean_pp']) < 1e-9, 'Unmatched replay contrasts')
    summary.update(games=288*rivals, wins={k: sum(sum(grid[k]) for grid in scores) for k in scores[0]},
                   replay_minus_base=gap, vs_parent={arm: effect(arm, 'parent') for arm in ARMS},
                   vs_hard_control={arm: effect(arm, 'hard_control') for arm in ARMS})


def summarize(devices, parents):
    for device in devices:
        parent_gains(device)
    runs = [t for d in devices for t in d['training'].values()]
    games = sum(t['games'] for t in runs)
    require(len(runs) == 4 and all(t['games'] == GAMES*plan.ROUNDS and t['updates'] == plan.ROUNDS for t in runs),
            'Incomplete replay training')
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
                games_per_arm={str(n): GAMES*n for n in (plan.MID, plan.ROUNDS)},
                note='Replay minus base at 3e-6. Both compute historical KL. Only replay applies it. '
                     'Paired 95% intervals cluster by opening within two fixed development grids and '
                     'condition on the trained policies. Each control contributes once. History sizes '
                     'measure compressed bytes per snapshot. KL averages weight each refresh equally. '
                     'Summary efficiency uses mean training GPU-hours per learner. Per-grid gains use '
                     'paired GPU-hours. Clocks exclude panels and omit restarted runs.')


def report(attempt, controller=None):
    spec = protocol()
    _, course, scripts = plan._sealed(attempt.parent)
    spec = replace(spec, course=course)
    doc, lanes, pins = plan.read_plan(attempt.parent)
    jobs = doc['jobs']
    require(fingerprint([doc, lanes, pins]) == spec.manifest and jobs == plan.jobs()
            and pins[plan.PAST] == plan.PAST_SHA, 'Wrong replay jobs or frozen rival')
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
