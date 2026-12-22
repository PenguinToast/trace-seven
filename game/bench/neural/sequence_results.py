"""E1276. Evaluate order supervision against an independently optimized probe.

Run sequence_results.py ATTEMPT [--controller LOG] from operator game/.
Base (probe) and Sequence (shared gradients) use the same auxiliary target,
matched openings, shared controls within each grid and ordinary gameplay.
Screen for replication on Runner transfer at 40. Keep label accuracy, Hard,
Corp and timing separate. All clocks condition on uninterrupted training.
"""
import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_gate import _adapt
from dual_report import digest, require
import forecast_results as forecast
import queue_sequence as worker
from scorecard import SIDES, TRANSFER
import sequence_plan as plan
from span_window import _bind
import tempo_results as paired


RATE = 3e-6
NAMES = ('base', 'sequence')
COUNTS = ('events', 'roots', 'multiple', 'matched', 'classes', 'varying', 'nonzero')


def protocol():
    require(plan.TARGET == Path('.neural/cloud-sequence-e1276') and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('sequence-a', 'sequence-b')
            and tuple(plan.LANES) == paired.base.LANES
            and plan.SEEDS == {'sequence-a': (1873, 1873), 'sequence-b': (1879, 1879)}
            and plan.TREATMENT == {'sequence-a': 1, 'sequence-b': 0}
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[name+'-0'] == plan.WORKLOADS[name+'-1'] for name in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2
            and all(worker.rate(job, slot) == RATE for job in plan.SEEDS for slot in (0, 1))
            and all(re.fullmatch('[0-9a-f]{64}', pin or '')
                    for pin in (plan.PLAN, plan.LAUNCH, *plan.WORKLOADS.values())), 'Changed E1276 schedule')
    return forecast.Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                          seeds=plan.SEEDS, arms={k: {} for k in plan.LANES}, manifest=plan.PLAN,
                          launch=plan.LAUNCH, reference=plan.REFERENCE)


def _coverage(files, runs):
    check = _adapt(paired.coverage, 'from stream_epoch import verify', 'from queue_sequence import verify')
    return check(files, runs, streamed=True)


# Reuse the verified forecast optimizer and distance accounting. The E1272
# label definition, sparse coverage and auxiliary step counts are checked
# by queue_sequence on every marker in the archive, including restored ones.
_forecast = _bind(forecast.training, plan=plan)


def training(files, course, name, lane, rate):
    mode = 'shared' if plan.LANES.index(lane) == plan.TREATMENT[name] else 'probe'
    seed = plan.SEEDS[name][0]
    parent = course.parents[name]
    expected = course.assignment(seed, lane, digest(files[lane+'-workload.json']))
    require(rate == parent['rate'] == RATE and expected == dict(
        seed=seed, workload=plan.WORKLOADS[name+'-0'], parent=parent, rate=rate, entropy=.003,
        shared=True, forecast=mode), 'Wrong Sequence parent, rate or arm')
    result = _forecast(files, course, seed, lane, mode)
    result.update(rate=rate, mode=mode)
    for start, end in ((0, plan.MID), (plan.MID, plan.ROUNDS)):
        stats = []
        for i in range(start, end):
            row = json.loads(files[f'{lane}/{i:04d}.ready.json'])
            log = row['log']
            require(not {'stitch', 'age', 'placement'} & row.keys()
                    and not any({'effective_lr', 'future_labels'} & item.keys() for item in log[:-1]),
                    'Mixed interventions or repeated label evidence')
            stats.append(log[-1]['future_labels']['stats'])
        metrics = result['epoch2'][str(end)]['forecast']
        counts = {key: sum(r[key] for r in stats) for key in COUNTS}
        require(metrics['eligible'] == counts['roots'] == metrics['by_seat']['runner']['eligible']
                and metrics['by_seat']['corp']['eligible'] == 0
                and metrics['steps'] == result['adam_steps'][str(end)]-parent['adam_steps'],
                'Unmatched order labels or optimizer steps')
        metrics['order'] = counts
    return result


# E983 names its second arm fast. Retain the exact paired-opening arithmetic
# at fixed rate and use the actual treatment label in all published records.
_detail = _bind(paired.detail, worker=worker, plan=plan, training=training, RATES=dict(base=RATE, fast=RATE))


def detail(files, panels, *, slot, course):
    require(type(slot) is int and slot in (0, 1) and plan.TREATMENT[tuple(plan.SEEDS)[slot]] == 1-slot,
            'Wrong Sequence assignment')
    logs = [json.loads(files[f'{lane}/0000.ready.json'])['log'] for lane in plan.LANES]
    first, second = (log[-4] for log in logs)
    require(files['lane0/0000.choices.json'] == files['lane1/0000.choices.json']
            and all(first[k] == second[k] and re.fullmatch('[0-9a-f]{64}', first[k])
                    for k in ('rollout_sha256', 'behavior_sha256'))
            and first['decisions'] == second['decisions'] > 0, 'Changed opening inputs or behavior')
    result = _detail(files, panels, slot=slot, course=course)
    worker.match_opening(*(log[-1]['future_labels'] for log in logs))
    arms = result['training']
    arms['sequence'] = arms.pop('fast')
    for row in result['rows']:
        row['sequence'] = row.pop('fast')
        row['sequence_caps'] = row.pop('fast_caps')
        row['_scores']['sequence'] = row['_scores'].pop('fast')
    return result


_combine = _bind(_adapt(paired.combine, "gap = effect('fast', 'base')", "gap = effect('sequence', 'base')"),
                 RATES=NAMES)


def combine(summary, rows, *, hours=None):
    require(paired.plan.ROUNDS == plan.ROUNDS == 40, 'Different paired endpoint')
    _combine(summary, rows, hours=hours)
    summary['sequence_minus_base'] = summary.pop('fast_minus_base')


def replication(rows):
    """Require the same E1259 transfer screen, independent of Hard and auxiliary accuracy."""
    table = {(r['update'], r['seat'], r['opponent']): r['sequence_minus_base'] for r in rows}
    require(len(table) == len(rows)
            and set(table) == {(t, s, k) for t in (16, 40) for s in SIDES for k in paired.GROUPS},
            'Missing or repeated comparison')
    runner = table[40, 'runner', 'transfer']
    rivals = {k: table[40, 'runner', k] for k in TRANSFER}
    require([sum(v['net_by_grid'][i] for v in rivals.values()) for i in (0, 1)] == runner['net_by_grid'],
            'Unmatched Runner transfer rivals')
    lower = runner['paired95_pp'] is not None and runner['paired95_pp'][0] > 0
    positive = all(v > 0 for v in runner['net_by_grid'])
    improved = [k for k, v in rivals.items() if v['pp'] > 0]
    return dict(runner_transfer_40=runner, positive_lower_bound=lower, both_grids_positive=positive,
                improved_rivals=improved, passes=lower and positive and len(improved) >= 2,
                corp_transfer_loss=table[40, 'corp', 'transfer']['pp'] < 0,
                transfer_reversals=[s for s in SIDES
                                    if table[16, s, 'transfer']['pp']*table[40, s, 'transfer']['pp'] < 0])


_summarize = _bind(paired.summarize, plan=plan, combine=combine)


def summarize(devices, parents):
    result = _summarize(devices, parents)
    result['replication'] = replication(result['summary'])
    result['note'] = (
        'Sequence (shared order gradients) minus base (detached probe) at fixed 3e-6. '
        'Paired 95% intervals cluster opponents by opening within two fixed development grids and '
        'condition on the trained policies. Count shared controls once. Mean training GPU-hours per '
        'learner exclude panels and restarted clocks. Forecast scores cover the second pass in each '
        'phase over first Runner main menus. Only Runner transfer at 40 screens for replication. '
        'Review Corp losses, reversals and independent replications before changing defaults.')
    return result


report = _bind(paired.report, protocol=protocol, plan=plan, detail=detail, summarize=summarize,
               _coverage=_coverage)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
