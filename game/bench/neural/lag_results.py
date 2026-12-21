"""E1165. Verify matched Runner bootstrap delays against ordinary PPO on two grids.

Run lag_results.py ATTEMPT [--controller LOG] from operator game/. Keep
Hard separate. Require E1115's Runner transfer screen and no more than a
two-point decline in the paired Corp transfer estimate at update 40.
"""
import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import age_results
from circuit_gate import _adapt
from dual_report import require
from forecast_results import Study
import lag_gate
import lag_plan as plan
import queue_lag as worker
from span_window import _bind
import tempo_results as paired


def protocol():
    require(plan.TARGET.name == 'cloud-lag-e1165' and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == lag_gate.JOBS == ('lag-a', 'lag-b')
            and tuple(plan.LANES) == paired.base.LANES
            and plan.SEEDS == {'lag-a': (1669, 1669), 'lag-b': (1693, 1693)}
            and plan.TREATMENT == {'lag-a': 1, 'lag-b': 0}
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[job+'-0'] == plan.WORKLOADS[job+'-1'] for job in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2
            and all(worker.rate(job, slot) == 3e-6 for job in plan.SEEDS for slot in (0, 1))
            and all(re.fullmatch('[0-9a-f]{64}', pin or '')
                    for pin in (plan.PLAN, plan.LAUNCH, *plan.WORKLOADS.values())), 'Changed E1165 schedule')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS, seeds=plan.SEEDS,
                 arms={lane: {} for lane in plan.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def _coverage(files, runs):
    check = _adapt(paired.coverage, 'from stream_epoch import verify', 'from queue_lag import verify')
    return check(files, runs, rounds=plan.ROUNDS, streamed=True)


_training = _bind(paired.training, plan=plan)


def training(files, course, name, lane, rate):
    require(rate == 3e-6, 'E1165 requires a fixed learning rate')
    result = _training(files, course, name, lane, rate)
    device, slot = tuple(plan.SEEDS).index(name), plan.LANES.index(lane)
    totals = dict.fromkeys(('runner', 'corp', 'eligible', 'changed', 'flips'), 0)
    for i in range(plan.ROUNDS):
        row = json.loads(files[f'{lane}/{i:04d}.ready.json'])
        require('lag' in row and not {'placement', 'age'} & row.keys(), 'Missing lag or mixed treatment')
        proof = row['lag']
        lag_gate.verify(proof, device, i, False, slot=slot, log=row['log'])
        for key in totals:
            totals[key] += proof[key]
    require(totals['eligible'] > 0, 'Missing eligible Runner decisions')
    result['lag'] = dict(totals, enabled=lag_gate.assignment(device, slot),
                         changed_fraction=totals['changed']/totals['eligible'],
                         flip_fraction=totals['flips']/totals['eligible'])
    return result


# The E983 reader checks the complete worker archive, paired schedules, AdamW
# origin, opening shuffles, panel scores and family contrasts. Both rates are
# equal here. Relabel its second arm before joining the grids.
_detail = _bind(paired.detail, worker=worker, plan=plan, training=training, RATES=dict(base=3e-6, fast=3e-6))


def detail(files, panels, *, slot, course):
    require(type(slot) is int and slot in (0, 1) and plan.TREATMENT[tuple(plan.SEEDS)[slot]] == 1-slot,
            'Changed lag assignment')
    result = _detail(files, panels, slot=slot, course=course)
    left, right = (json.loads(files[f'{lane}/0000.ready.json'])['lag'] for lane in plan.LANES)
    require(files['lane0/0000.choices.json'] == files['lane1/0000.choices.json']
            and all(left[k] == right[k] for k in ('before', 'counts', 'corp', 'rollout_sha256', 'behavior_sha256')),
            'Unmatched opening actions, behavior or credit')
    arms = result['training']
    arms['lag'] = arms.pop('fast')
    for row in result['rows']:
        row['lag'] = row.pop('fast')
        row['lag_caps'] = row.pop('fast_caps')
        row['_scores']['lag'] = row['_scores'].pop('fast')
    return result


_combine = _bind(_adapt(paired.combine, "gap = effect('fast', 'base')", "gap = effect('lag', 'base')"),
                 RATES=('base', 'lag'))


def combine(summary, rows, *, hours=None):
    require(paired.plan.ROUNDS == plan.ROUNDS == 40, 'Different paired endpoint')
    _combine(summary, rows, hours=hours)
    summary['lag_minus_base'] = summary.pop('fast_minus_base')


def replication(rows):
    """Preserve the earlier Runner criteria. The Corp limit applies to the point estimate."""
    screen = age_results.replication([dict(r, age_minus_base=r['lag_minus_base']) for r in rows])
    corp, = (r['lag_minus_base'] for r in rows
             if (r['update'], r['seat'], r['opponent']) == (40, 'corp', 'transfer'))
    guard = corp['pp'] >= -2.
    return dict(screen, runner_screen=screen['passes'], corp_transfer_40=corp, corp_guard=guard,
                passes=screen['passes'] and guard)


_summarize = _bind(paired.summarize, plan=plan, combine=combine)


def summarize(devices, parents):
    result = _summarize(devices, parents)
    result['replication'] = replication(result['summary'])
    result['note'] = (
        'Lag minus base at fixed 3e-6. Paired intervals cluster by opening within the two '
        'development grids and condition on these policies. Apply the Runner transfer '
        'screen and the Corp transfer point estimate floor of -2 pp at update 40. '
        'Review Hard and midpoint reversals separately. Lag change and sign flip fractions '
        'use eligible voluntary Runner decisions. GPU time excludes panels and restarted clocks.')
    return result


report = _bind(paired.report, protocol=protocol, plan=plan, detail=detail, summarize=summarize,
               _coverage=_coverage)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
