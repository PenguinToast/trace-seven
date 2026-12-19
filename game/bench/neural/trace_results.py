"""Verify E513 matched Runner credit forks without deserializing checkpoints.

From game/ run python -IB bench/neural/trace_results.py ATTEMPT [--controller LOG].
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
from index_replicates import sha256
from mix_results import matched_summary
from ordered_curve_results import coverage
import ordered_learner
import runner_trace
from tail_results import contrasts
import trace_plan as plan
import window_results


def protocol():
    require(plan.TARGET.name == 'cloud-trace-e513' and plan.ROUNDS == 40
            and all(map(sha256, (plan.PLAN, plan.LAUNCH, plan.REFERENCE, plan.SIM)))
            and list(plan.SEEDS.items()) == [('trace-a', (719, 719)), ('trace-b', (727, 727))]
            and plan.TREATMENT == {'trace-a': 1, 'trace-b': 0}
            and (runner_trace.RATE, runner_trace.GAIN) == (.865, .847)
            and set(plan.WORKLOADS) == {f'{name}-{i}' for name in plan.SEEDS for i in (0, 1)}
            and all(plan.WORKLOADS[k+'-0'] == plan.WORKLOADS[k+'-1'] for k in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2 and all(map(sha256, plan.WORKLOADS.values())),
            'Changed Runner trace protocol or schedules')
    for module in (runner_trace, ordered_learner):
        path = Path(module.__file__)
        require(digest(path.read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[path.name],
                'Changed Runner trace or ordered PPO verifier')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                   seeds=plan.SEEDS, arms={lane: {} for lane in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def training(files, slot, rounds):
    """Match the opening through unmodified credit before the first policy update."""
    require(type(slot) is int and slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched Runner credit schedules')
    report, opening = {}, None
    for arm, lane in (('control', base.LANES[slot]), ('trace', base.LANES[1-slot])):
        logs = []
        for i in range(rounds):
            key = f'{lane}/{i:04d}'
            log = json.loads(files[key+'.ready.json'])['log']
            update, = (r for r in log if 'iteration' in r)
            require(update['iteration'] == i and all('actor_mix' not in r for r in log)
                    and all(('runner_trace' in r) == (r is update) for r in log),
                    'Missing or misplaced Runner trace evidence')
            raw = runner_trace.check(update, arm == 'trace')
            info = update['runner_trace']
            if i == 0:
                proof = (raw, update['rollout_sha256'], files[key+'.choices.json'],
                         json.loads(files[key+'.audit.json'])['checked'],
                         {k: v for k, v in info.items() if k != 'enabled'})
                if opening is None:
                    opening = proof
                require(proof == opening, 'Changed opening actions, verification or pre-treatment credit')
            logs.append(info)
        sums = {k: sum(r[k] for r in logs) for k in ('runner_rows', 'voluntary', 'changed', 'flips',
                                                     'active_games', 'base_squared', 'trace_squared')}
        report[arm] = dict(lane=lane, **sums, rms_ratio=(sums['trace_squared']/sums['base_squared'])**.5)
    return report


def detail(files, panels, *, slot):
    rows = list(contrasts(panels, base.LANES[slot], base.LANES[1-slot]))
    for row in rows:
        row['trace'] = row.pop('tail')
        row['trace_caps'] = row.pop('tail_caps')
    return dict(training=training(files, slot, plan.ROUNDS), rows=rows)


def summarize(devices):
    summary = matched_summary(devices, plan.SEEDS,
                              'Runner trace minus ordinary credit. Opening behavior uses the pre-treatment digest. '
                              'RMS ratios compare the same voluntary Runner rows, hypothetical for control. '
                              'Intervals cluster by opening within each development grid. Hard is separate '
                              'from transfer. Training excludes panels and resumed clocks. '
                              'Development only, with two training seeds and no pooled interval.')
    # Retain both independent intervals. Equal-sized grids have equal weight.
    for row, left, right in zip(summary['summary'], *(d['detail']['rows'] for d in devices), strict=True):
        row.update({k: left[k]+right[k] for k in ('games', 'control', 'trace', 'gains', 'losses',
                                                  'control_caps', 'trace_caps')})
        row['by_grid_paired95_pp'] = [left['paired95_pp'], right['paired95_pp']]
    return summary


def report(attempt, controller=None):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([base.device(attempt, job, receipts[job['name']], i, pins, plan, spec,
                                  scripts=plan.SCRIPTS, coverage=coverage, window_check=window_results.terminal,
                                  matched=True, detail=partial(detail, slot=i)) for i, job in enumerate(jobs)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
