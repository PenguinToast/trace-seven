"""E1304. Independent replication of E1276 with unchanged outcome definitions.

Retain E1276's arm names and replication screen in the report. Apply them
to the two new paired trials alone before examining any combined score.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cadence_plan as plan
import queue_cadence as worker
import sequence_results as original
from circuit_gate import _adapt
from dual_report import require
from span_window import _bind


def protocol():
    expected = {'cadence-a': (1993, 1993), 'cadence-b': (1997, 1997)}
    require(plan.TARGET == Path('.neural/cloud-cadence-e1304') and (plan.ROUNDS, plan.MID) == (40, 16)
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == tuple(expected) and plan.SEEDS == expected
            and plan.TREATMENT == {'cadence-a': 1, 'cadence-b': 0}
            and tuple(plan.LANES) == original.paired.base.LANES
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in expected for slot in (0, 1)}
            and all(plan.WORKLOADS[name+'-0'] == plan.WORKLOADS[name+'-1'] for name in expected)
            and len(set(plan.WORKLOADS.values())) == 2
            and not set(plan.WORKLOADS.values()).intersection(original.plan.WORKLOADS.values())
            and all(worker.rate(job, slot) == original.RATE for job in expected for slot in (0, 1))
            and all(re.fullmatch('[0-9a-f]{64}', pin or '')
                    for pin in (plan.PLAN, plan.LAUNCH, *plan.WORKLOADS.values())), 'Changed replication')
    return original.forecast.Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                                   seeds=plan.SEEDS, arms={k: {} for k in plan.LANES}, manifest=plan.PLAN,
                                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def _coverage(files, runs):
    check = _adapt(original.paired.coverage, 'from stream_epoch import verify', 'from queue_cadence import verify')
    return check(files, runs, streamed=True)


_forecast = _bind(original.forecast.training, plan=plan)
training = _bind(original.training, plan=plan, _forecast=_forecast)
_detail = _bind(original.paired.detail, worker=worker, plan=plan, training=training,
                RATES=dict(base=original.RATE, fast=original.RATE))
detail = _bind(original.detail, worker=worker, plan=plan, _detail=_detail)
_summarize = _bind(original.paired.summarize, plan=plan, combine=original.combine)
summarize = _bind(original.summarize, _summarize=_summarize)
report = _bind(original.paired.report, protocol=protocol, plan=plan, detail=detail, summarize=summarize,
               _coverage=_coverage)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
