"""E907. Compare shared forecast gradients with a detached probe on paired openings.

Read the two terminal archives without loading a model or optimizer:
python -IB bench/neural/forecast_results.py ATTEMPT [--controller LOG]
"""
import argparse
from dataclasses import dataclass, field, replace
from functools import partial
import json
import re
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import forecast_plan as plan
import group_clock
import group_results
import heads_replicates as heads
from ordered_curve_results import coverage
import queue_forecast as worker
from scorecard import SIDES
from shared_results import gate_times
from span_results import GROUPS
from tail_results import contrasts
from warm_results import paired_curves
from window_results import terminal


@dataclass(frozen=True)
class Study(heads.Study):
    # Bind the signed E900 origins locally, never from the learner's own logs.
    course: object = field(default=None, compare=False, repr=False)


def protocol():
    require(all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
            'Missing sealed E907 inputs')
    require(plan.TARGET.name == group_clock.FORECAST and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('forecast-a', 'forecast-b')
            and plan.TREATMENT == {'forecast-a': 1, 'forecast-b': 0}
            and plan.SEEDS == {'forecast-a': (1481, 1481), 'forecast-b': (1483, 1483)}
            and all(plan.WORKLOADS[name+'-0'] == plan.WORKLOADS[name+'-1'] for name in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2, 'Wrong forecast schedule or arm assignments')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS, seeds=plan.SEEDS,
                 arms={k: {} for k in base.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def training(files, course, seed, lane, mode):
    """Add diagnostics for the second PPO pass over each accepted update."""
    labels, stats = [], []

    def collect(log, expected):
        require(expected['forecast'] == mode, 'Swapped forecast arms')
        labels.append(log[-1]['future_labels'])
        stats.append(log[-2]['ppo']['forecast'])

    result = group_results.training(files, seed, lane, .003, adapter=course, check=collect)
    for start, end in ((0, plan.MID), (plan.MID, plan.ROUNDS)):
        rows = stats[start:end]
        n = sum(r['eligible'] for r in rows)
        by_seat = {side: {k: sum(r[side][k] for r in labels[start:end]) for k in ('eligible', 'voluntary')}
                   for side in SIDES}
        require(n == sum(s['eligible'] for s in by_seat.values()), 'Unmatched label counts')
        result['epoch2'][str(end)]['forecast'] = dict(
            steps=rows[-1]['steps'], eligible=n, by_seat=by_seat,
            mean_squared_distance=sum(r['squared_error'] for r in rows)/n if n else None,
            mean_zero_distance=sum(r['zero_error'] for r in rows)/n if n else None)
    return result


def detail(files, panels, *, slot, course):
    name = worker.CROSSOVER.jobs[slot]
    seed = plan.SEEDS[name][0]
    require(files['lane0-workload.json'] == files['lane1-workload.json']
            and digest(files['lane0-workload.json']) == plan.WORKLOADS[name+'-0'], 'Unmatched forecast workloads')
    # Includes both primary tapes, both passes, cumulative head age and
    # matching labels at update zero. Restarts must satisfy the same checks.
    worker.CROSSOVER.verify_archive(name, files)
    probe, shared = base.LANES[slot], base.LANES[1-slot]
    arms = {mode: training(files, course, seed, lane, mode)
            for mode, lane in (('probe', probe), ('shared', shared))}
    rows = list(contrasts(panels, probe, shared))
    for row in rows:
        for key, mode in (('control', 'probe'), ('tail', 'shared')):
            row[mode] = row.pop(key)
            row[mode+'_caps'] = row.pop(key+'_caps')
    new, old = (panels[lane+'-40'][1] for lane in (shared, probe))
    families = {s: {k: family_effects(new, old, s, GROUPS[k]) for k in ('hard', 'transfer')} for s in SIDES}
    return dict(parent=course.parents[name], training=arms, rows=rows, families=families,
                gates=gate_times(json.loads(files['study.json'])))


def parent_gains(device):
    """Join the already verified parent comparisons with the same-age contrasts."""
    gains = {(r['lane'], r['seat'], r['opponent']): r for r in device['rows']}
    arms = device['detail']['training']
    for row in device['detail']['rows']:
        n = str(row['update'])
        row['vs_parent'] = {}
        for mode, arm in arms.items():
            gain = gains[arm['lane'], row['seat'], row['opponent']]
            require(row['games'] == gain['games'] and row[mode] == gain['at'+n]
                    and row.setdefault('parent', gain['direct']) == gain['direct'], 'Unmatched parent comparison')
            delta = gain['from_direct_'+n].copy()
            if row['update'] == plan.ROUNDS and not device['resumed']:
                delta['pp_per_paired_gpu_hour'] = delta['pp']*3600/device['totals']['seconds']
            row['vs_parent'][mode] = delta


def report(attempt, controller=None):
    spec = protocol()
    _, course, scripts = plan._sealed(attempt.parent)
    spec = replace(spec, course=course)
    # _sealed already hashes the full input archive via dual_queue.plan. Tie
    # these small manifests to the same digest without rereading the archive.
    doc, lanes, pins = plan.read_plan(attempt.parent)
    jobs = doc['jobs']
    require(plan.fingerprint([doc, lanes, pins]) == spec.manifest and jobs == plan.jobs()
            and pins[plan.PAST] == plan.PAST_SHA, 'Wrong forecast jobs or frozen rival')
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    view = SimpleNamespace(SEEDS=plan.SEEDS, SIM=plan.SIM, WORKLOADS=plan.WORKLOADS,
                           REGISTRATIONS=plan.REGISTRATIONS,
                           PARENTS={k: p['checkpoint'] for k, p in course.parents.items()})
    devices = [base.device(attempt, j, receipts[j['name']], i, pins, view, spec, grouped=True, matched=True,
                           scripts=scripts, coverage=partial(coverage, streamed=True), window_check=terminal,
                           detail=partial(detail, slot=i, course=course)) for i, j in enumerate(jobs)]
    for d in devices:
        parent_gains(d)
    games = sum(t['games'] for d in devices for t in d['training'].values())
    require(games == 69120, 'Incomplete forecast training')
    pooled, summary = paired_curves(devices, plan.SEEDS, view.PARENTS)
    if pooled is not None:
        elapsed = sum(d['totals']['through_panels_s'] for d in devices)
        pooled.update(through_panels_gpu_seconds=elapsed, through_panels_games_h=games*3600/elapsed,
                      through_panels_voluntary_s=pooled['decisions']/elapsed)
    return dict(devices=devices, pooled=pooled, summary=summary, games=games,
                games_per_arm={'16': 6912, '40': 17280},
                note='Shared minus detached probe. Paired intervals cluster by opening within each parent. '
                     'The two development grids have no pooled interval. Epoch 2 covers updates 1–16 and 17–40. '
                     'Forecast distances average over eligible decisions. Parent gains per GPU-hour use the '
                     'entire concurrent pair through training, excluding panels. Resumes omit wall rates.')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
