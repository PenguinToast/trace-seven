"""E1115. Compare Runner decision-clock weighting against matched ordinary PPO.

Run age_results.py ATTEMPT [--controller LOG] from operator game/. The
strength screen uses only Runner transfer at 40. Retain both grids, Hard,
Corp, checkpoints, repairs and elapsed training as separate diagnostics.
"""
import argparse
import json
from math import fsum
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import age_gate
import age_plan as plan
from circuit_gate import _adapt
from dual_report import require
from forecast_results import Study
import queue_age as worker
from scorecard import TRANSFER
from span_window import _bind
import tempo_results as paired


def protocol():
    require(plan.TARGET.name == 'cloud-age-e1115' and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('age-a', 'age-b')
            and tuple(plan.LANES) == paired.base.LANES
            and plan.SEEDS == {'age-a': (1621, 1621), 'age-b': (1627, 1627)}
            and plan.TREATMENT == {'age-a': 1, 'age-b': 0}
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[job+'-0'] == plan.WORKLOADS[job+'-1'] for job in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2
            and all(worker.rate(job, slot) == 3e-6 for job in plan.SEEDS for slot in (0, 1))
            and all(re.fullmatch('[0-9a-f]{64}', pin or '')
                    for pin in (plan.PLAN, plan.LAUNCH, *plan.WORKLOADS.values())), 'Changed E1115 schedule')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40, seeds=plan.SEEDS,
                 arms={k: {} for k in plan.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def _coverage(files, runs):
    check = _adapt(paired.coverage, 'from stream_epoch import verify', 'from queue_age import verify')
    return check(files, runs, streamed=True)


_training = _bind(paired.training, plan=plan)


def training(files, course, name, lane, rate):
    require(rate == 3e-6, 'E1115 requires a fixed learning rate')
    device, slot = tuple(plan.SEEDS).index(name), plan.LANES.index(lane)
    result = _training(files, course, name, lane, rate)
    evidence = []
    for i in range(plan.ROUNDS):
        row = json.loads(files[f'{lane}/{i:04d}.ready.json'])
        require('placement' not in row and 'age' in row, 'Missing age evidence or unexpected placement')
        age_gate.verify(row['age'], device, i, False, slot=slot, log=row['log'])
        evidence.append(row['age'])
    totals = {k: sum(r[k] for r in evidence) for k in ('runner', 'corp', 'late', 'changed')}
    mass = fsum(r['mass'] for r in evidence)
    squared = fsum(r['squared'] for r in evidence)
    result['clock'] = dict(totals, enabled=evidence[0]['enabled'], mean_weight=mass/totals['runner'],
                           effective_fraction=mass**2/(totals['runner']*squared))
    return result


# E983 calls its second arm "fast". Reuse the paired reader with equal
# rates, then label the intervention before any contrasts are accumulated.
_detail = _bind(paired.detail, worker=worker, plan=plan, training=training, RATES=dict(base=3e-6, fast=3e-6))


def detail(files, panels, *, slot, course):
    require(slot in (0, 1) and plan.TREATMENT[tuple(plan.SEEDS)[slot]] == 1-slot,
            'Changed decision-clock assignment')
    opening = [json.loads(files[f'{lane}/0000.ready.json']) for lane in plan.LANES]
    first = [r['log'][-4] for r in opening]
    # The intervention starts in PPO. Compare pre-treatment evidence only.
    require(files['lane0/0000.choices.json'] == files['lane1/0000.choices.json']
            and all(first[0][k] == first[1][k] and re.fullmatch('[0-9a-f]{64}', first[0][k])
                    for k in ('rollout_sha256', 'behavior_sha256'))
            and first[0]['decisions'] == first[1]['decisions'] > 0, 'Changed opening inputs or behavior')
    result = _detail(files, panels, slot=slot, course=course)
    require(all(opening[0]['age'][k] == opening[1]['age'][k] for k in ('before', 'counts', 'corp')),
            'Unmatched opening targets or Runner clocks')
    arms = result['training']
    arms['age'] = arms.pop('fast')
    for row in result['rows']:
        row['age'] = row.pop('fast')
        row['age_caps'] = row.pop('fast_caps')
        row['_scores']['age'] = row['_scores'].pop('fast')
    return result


_combine = _bind(_adapt(paired.combine, "gap = effect('fast', 'base')", "gap = effect('age', 'base')"),
                 RATES=('base', 'age'))


def combine(summary, rows, *, hours=None):
    require(paired.plan.ROUNDS == plan.ROUNDS == 40, 'Different paired endpoint')
    _combine(summary, rows, hours=hours)
    summary['age_minus_base'] = summary.pop('fast_minus_base')


def replication(rows):
    """Apply the E983 screen without selecting on Hard or the midpoint."""
    table = {(r['update'], r['seat'], r['opponent']): r['age_minus_base'] for r in rows}
    require(len(table) == len(rows), 'Duplicate paired comparison')
    runner = table[40, 'runner', 'transfer']
    corp = table[40, 'corp', 'transfer']
    rivals = {k: table[40, 'runner', k] for k in TRANSFER}
    require([sum(v['net_by_grid'][i] for v in rivals.values()) for i in (0, 1)] == runner['net_by_grid'],
            'Unmatched Runner transfer rivals')
    interval = runner['paired95_pp']
    lower = interval is not None and interval[0] > 0
    positive = all(v > 0 for v in runner['net_by_grid'])
    improved = [k for k, v in rivals.items() if v['pp'] > 0]
    return dict(runner_transfer_40=runner, positive_lower_bound=lower, both_grids_positive=positive,
                improved_rivals=improved, passes=lower and positive and len(improved) >= 2,
                corp_transfer_loss=corp['pp'] < 0,
                transfer_reversals=[seat for seat in ('corp', 'runner')
                                    if table[16, seat, 'transfer']['pp']*table[40, seat, 'transfer']['pp'] < 0])


_summarize = _bind(paired.summarize, plan=plan, combine=combine)


def summarize(devices, parents):
    result = _summarize(devices, parents)
    result['replication'] = replication(result['summary'])
    result['note'] = (
        'Age minus base at fixed 3e-6. Paired 95% intervals cluster by opening within two fixed grids '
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
