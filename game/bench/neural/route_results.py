"""E1174. Verify both full training clocks and four independent policy trajectories.

Run route_results.py ATTEMPT after both publications finish. Timing modes
alternate within every learner. Strength comparisons measure change since
the shared parent, without assigning either endpoint to an inference mode.
"""
import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_gate import _adapt
from dual_report import digest, require
from forecast_results import Study
import route_gate
import route_plan as plan
import route_timing
import queue_route as worker
from span_window import _bind
import tempo_results as paired
from warm_results import paired_grids


def protocol():
    require(plan.TARGET.name == 'cloud-route-e1174' and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == route_gate.JOBS == ('route-a', 'route-b')
            and tuple(plan.LANES) == paired.base.LANES
            and plan.SEEDS == {'route-a': (1697, 1699), 'route-b': (1709, 1721)}
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[job+'-0'] == plan.WORKLOADS[job+'-1'] for job in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2
            and all(worker.rate(job, slot) == 3e-6 for job in plan.SEEDS for slot in (0, 1))
            and all(re.fullmatch('[0-9a-f]{64}', pin or '')
                    for pin in (plan.PLAN, plan.LAUNCH, *plan.WORKLOADS.values())), 'Changed schedule')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS, seeds=plan.SEEDS,
                 arms={lane: {} for lane in plan.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def _coverage(files, runs):
    check = _adapt(paired.coverage, 'from stream_epoch import verify', 'from queue_route import verify')
    return check(files, runs, rounds=plan.ROUNDS, streamed=True)


training = _bind(_adapt(paired.training, 'seed = plan.SEEDS[name][0]',
                         'seed = plan.SEEDS[name][plan.LANES.index(lane)]'), plan=plan)


def detail(files, panels, *, slot, course):
    name = worker.CROSSOVER.jobs[slot]
    require(files['lane0-workload.json'] == files['lane1-workload.json']
            and digest(files['lane0-workload.json']) == plan.WORKLOADS[name+'-0'], 'Different openings')
    worker.CROSSOVER.verify_archive(name, files)
    clock = json.loads(files['study.json'])['clock']
    timing = route_timing.score(files, clock, slot)
    arms = {lane: training(files, course, name, lane, 3e-6) for lane in plan.LANES}
    rows = []
    for age in (plan.MID, plan.ROUNDS):
        for seat in paired.SIDES:
            for opponent, rivals in paired.GROUPS.items():
                def wins(label, actor='net'):
                    keys = [(actor, r) if seat == 'corp' else (r, actor) for r in rivals]
                    return [sum(d.winners[k] == seat for k in keys) for d in panels[label][1]]
                scores = dict(parent=wins('direct'), control=wins('direct', 'hard'),
                              **{lane: wins(f'{lane}-{age}') for lane in plan.LANES})
                gains = [(a+b)/2-p for a, b, p in zip(scores['lane0'], scores['lane1'], scores['parent'],
                                                       strict=True)]
                require(len(gains) == 144, 'Expected a full opening grid')
                n = len(gains)*len(rivals)
                rows.append(dict(seat=seat, opponent=opponent, update=age, games=n,
                                 wins={k: sum(v) for k, v in scores.items()},
                                 pp=100*sum(gains)/n, _gains=gains))
    return dict(parent=course.parents[name], training=arms, timing=timing, rows=rows)


def summarize(devices, parents):
    require(all(len({d['openings'][lane][k] for d in devices for lane in plan.LANES}) == 4
                for k in ('rollout', 'actions', 'behavior')), 'Unexpected duplicate policy sampling')
    pooled, summary = paired_grids(devices, plan.SEEDS, parents)
    runs = [r for d in devices for r in d['training'].values()]
    require(len(runs) == 4 and all(r['games'] == 17280 and r['updates'] == 40 for r in runs),
            'Incomplete training')
    for total, *rows in zip(summary, *(d['detail']['rows'] for d in devices), strict=True):
        gain = paired.estimate([r.pop('_gains') for r in rows], len(paired.GROUPS[total['opponent']]))
        require(abs(total['mean_pp'] - gain['pp']) < 1.e-8, 'Unpaired strength change')
        total.update(vs_parent=gain, games_per_stream=sum(r['games'] for r in rows),
                     wins={k: sum(r['wins'][k] for r in rows) for k in rows[0]['wins']})
    if pooled is not None:
        elapsed = sum(d['totals']['through_panels_s'] for d in devices)
        pooled.update(through_panels_gpu_seconds=elapsed, through_panels_games_h=69120*3600/elapsed)
    return dict(devices=devices, pooled=pooled, games=69120, summary=summary,
                routing=route_timing.compare(*(d['detail']['timing'] for d in devices)),
                note='Average the two seeds within each opening before comparing with the parent. '
                     'Count the common Hard reference once per grid. Both seeds use both inference modes.')


report = _bind(paired.report, protocol=protocol, plan=plan, detail=detail, summarize=summarize, _coverage=_coverage)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
