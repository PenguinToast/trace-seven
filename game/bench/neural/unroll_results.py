"""E1278. Compare Runner recurrent boundaries with matched two-pass PPO.

Run unroll_results.py ATTEMPT [--controller LOG] from operator game/. The
strength screen uses only Runner transfer at 40. Retain both grids, Hard,
Corp, checkpoints, repairs and elapsed training as separate diagnostics.
"""
import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import unroll_gate
import unroll_plan as plan
from circuit_gate import _adapt
from dual_report import require
from forecast_results import Study
import queue_unroll as worker
from scorecard import TRANSFER
from span_window import _bind
import tempo_results as paired


def protocol():
    require(plan.TARGET.name == 'cloud-unroll-e1278' and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('unroll-a', 'unroll-b')
            and tuple(plan.LANES) == paired.base.LANES
            and plan.SEEDS == {'unroll-a': (1889, 1889), 'unroll-b': (1901, 1901)}
            and plan.TREATMENT == {'unroll-a': 1, 'unroll-b': 0}
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[job+'-0'] == plan.WORKLOADS[job+'-1'] for job in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2
            and all(worker.rate(job, slot) == 3e-6 for job in plan.SEEDS for slot in (0, 1))
            and all(re.fullmatch('[0-9a-f]{64}', pin or '')
                    for pin in (plan.PLAN, plan.LAUNCH, *plan.WORKLOADS.values())), 'Changed E1278 schedule')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40, seeds=plan.SEEDS,
                 arms={k: {} for k in plan.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def _coverage(files, runs):
    check = _adapt(paired.coverage, 'from stream_epoch import verify', 'from queue_unroll import verify')
    return check(files, runs, streamed=True)


_training = _bind(paired.training, plan=plan)


def training(files, course, name, lane, rate):
    require(rate == 3e-6, 'E1278 requires a fixed learning rate')
    device, slot = tuple(plan.SEEDS).index(name), plan.LANES.index(lane)
    result = _training(files, course, name, lane, rate)
    evidence = []
    for i in range(plan.ROUNDS):
        row = json.loads(files[f'{lane}/{i:04d}.ready.json'])
        require('unroll' in row and not ({'age', 'placement', 'stitch'} & row.keys()), 'Missing or mixed Unroll assignment')
        unroll_gate.verify(row['unroll'], device, i, False, slot=slot, log=row['log'])
        evidence.append(row['unroll'])
    passes = [p for r in evidence for p in r['passes']]
    counts = ('bundles', 'runner', 'corp', 'short', 'round', 'joins', 'cuts', 'batches', 'calls')
    result['memory'] = dict(enabled=evidence[0]['enabled'], blocks=sum(r['blocks'] for r in evidence),
                            passes=len(passes), **{k: sum(p[k] for p in passes) for k in counts})
    # Coverage counts histories once, independent of the number of PPO passes.
    result['reach'] = {key: sum(r['reach'][key] for r in evidence) for key in unroll_gate.COUNTS}
    require(result['reach']['games'] == 430 * plan.ROUNDS, 'Wrong ordinary-game coverage')
    return result


# E983 calls its second arm "fast". Reuse the paired reader with equal
# rates, then label the intervention before any contrasts are accumulated.
_detail = _bind(paired.detail, worker=worker, plan=plan, training=training, RATES=dict(base=3e-6, fast=3e-6))


def detail(files, panels, *, slot, course):
    require(slot in (0, 1) and plan.TREATMENT[tuple(plan.SEEDS)[slot]] == 1-slot,
            'Changed Unroll assignment')
    opening = [json.loads(files[f'{lane}/0000.ready.json']) for lane in plan.LANES]
    first = [r['log'][-4] for r in opening]
    # The intervention starts in PPO. Compare pre-treatment evidence only.
    require(files['lane0/0000.choices.json'] == files['lane1/0000.choices.json']
            and all(first[0][k] == first[1][k] and re.fullmatch('[0-9a-f]{64}', first[0][k])
                    for k in ('rollout_sha256', 'behavior_sha256'))
            and first[0]['decisions'] == first[1]['decisions'] > 0, 'Changed opening inputs or behavior')
    result = _detail(files, panels, slot=slot, course=course)
    worker.match_opening(*(r['unroll'] for r in opening))
    arms = result['training']
    arms['unroll'] = arms.pop('fast')
    for row in result['rows']:
        row['unroll'] = row.pop('fast')
        row['unroll_caps'] = row.pop('fast_caps')
        row['_scores']['unroll'] = row['_scores'].pop('fast')
    return result


_combine = _bind(_adapt(paired.combine, "gap = effect('fast', 'base')", "gap = effect('unroll', 'base')"),
                 RATES=('base', 'unroll'))


def combine(summary, rows, *, hours=None):
    require(paired.plan.ROUNDS == plan.ROUNDS == 40, 'Different paired endpoint')
    _combine(summary, rows, hours=hours)
    summary['unroll_minus_base'] = summary.pop('fast_minus_base')


def replication(rows):
    # Keep the exact E1259 decision rule independent of the primary result.
    from stitch_results import replication as screen
    return screen([dict(row, stitch_minus_base=row['unroll_minus_base']) for row in rows])


def reach(devices):
    # Count a possible recurrent path only when both endpoints are in
    # the same uninterrupted segment. Backward magnitude is a separate question.
    table = {}
    for arm, horizon in (('base', 16), ('unroll', 64)):
        records = [d['detail']['training'][arm] for d in devices]
        require(len(records) == 2 and all(r['memory']['enabled'] is (horizon == 64) for r in records),
                'Wrong recurrent assignment')
        counts = {k: sum(r['reach'][k] for r in records) for k in unroll_gate.COUNTS}
        table[arm] = dict(length=horizon, counts=counts, within=counts[f'same{horizon}'],
                          adjacent=counts[f'pair{horizon}'])
    return table


_summarize = _bind(paired.summarize, plan=plan, combine=combine)


def summarize(devices, parents):
    result = _summarize(devices, parents)
    result['replication'] = replication(result['summary'])
    result['reach'] = reach(devices)
    result['note'] = (
        'Continuous 64 minus 16 at fixed 3e-6. Paired 95% intervals cluster by opening within two fixed grids '
        'and condition on the trained policies. Each control counts once. Efficiency uses mean training '
        'GPU-hours per learner across four learners and excludes panels and restarted clocks. '
        'Use Runner transfer at 40 to screen for replication. Review Corp losses and direction reversals '
        'separately before changing defaults.')
    return result


report = _bind(paired.report, protocol=protocol, plan=plan, detail=detail, summarize=summarize,
               _coverage=_coverage)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
