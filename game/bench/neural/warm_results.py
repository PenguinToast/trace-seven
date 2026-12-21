"""E475. Verify the two paired continuations, including every rate and sparse receipt.

From game/ run python -B bench/neural/warm_results.py ATTEMPT [--controller LOG].
The worker checks the actual AdamW state. This reader binds the optimizer's
inherited age to the authenticated E428 checkpoint and counts the subsequent
ordered backward passes, without deserializing a model.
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
from ordered_curve_results import coverage
import ordered_learner
from scorecard import FINAL
from tail_results import contrasts
import warm_rate
import window_results


SEEDS = {'warm-a': (673, 673), 'warm-b': (677, 677)}


def protocol():
    import warm_plan as plan
    expected = {k: warm_rate.PARENTS[v[0]]['checkpoint'] for k, v in SEEDS.items()}
    require(plan.TARGET.name == 'cloud-warm-e475' and plan.ROUNDS == 40
            and list(plan.SEEDS.items()) == list(SEEDS.items()) and plan.PARENTS == expected
            and plan.TREATMENT == {'warm-a': 1, 'warm-b': 0}
            and (warm_rate.BASE, warm_rate.LOWER) == (3e-6, 1.5e-6)
            and set(plan.WORKLOADS) == {f'{name}-{i}' for name in SEEDS for i in (0, 1)}
            and all(plan.WORKLOADS[name+'-0'] == plan.WORKLOADS[name+'-1'] for name in SEEDS)
            and len({*plan.WORKLOADS.values(), *(p['workload'] for p in warm_rate.PARENTS.values())}) == 4,
            'Changed warm forks, parent assignments or matched schedules')
    for module in (warm_rate, ordered_learner):
        path = Path(module.__file__)
        require(digest(path.read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[path.name],
                'Changed rate or ordered PPO verifier')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def detail(files, panels, *, slot):
    """Summarize only after the standard curve checks and exact opening comparison."""
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched warm schedules')
    seed = tuple(SEEDS.values())[slot][0]
    control, lower = base.LANES[slot], base.LANES[1-slot]
    training = {}
    for name, lane, rate in (('control', control, 3e-6), ('lower', lower, 1.5e-6)):
        expected = warm_rate.assignment(seed, lane, digest(files[lane+'-workload.json']))
        require(expected['rate'] == rate, 'Reversed warm assignment')
        age = expected['parent']['adam_steps']
        steps = {'0': age}
        for i in range(40):
            log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
            timer = log[-1]
            require(timer.get('warm_rate') == expected and timer['effective_lr'] == rate
                    and not any('warm_rate' in r for r in log[:-1]), 'Changed warm prefix or rate')
            age += sum(p['backward'] for p in timer['ordered_ppo']['passes'])
            if i+1 in (16, 40):
                steps[str(i+1)] = age
        training[name] = dict(lane=lane, rate=rate, adam_steps=steps)
    rows = list(contrasts(panels, control, lower))
    for row in rows:
        row['lower'] = row.pop('tail')
        row['lower_caps'] = row.pop('tail_caps')
    return dict(parent=warm_rate.PARENTS[seed], training=training, rows=rows)


def paired_curves(devices, seeds_by_job, parents):
    """Validate matched warm forks and combine their two development grids."""
    require(all(d['openings']['lane0'] == d['openings']['lane1'] for d in devices),
            'Changed parent, repeated checkpoint, unmatched opening or reused grid')
    return paired_grids(devices, seeds_by_job, parents)


def paired_grids(devices, seeds_by_job, parents):
    """Combine independent grids after the study has checked its own opening design."""
    a, b = devices
    require(all((d['slot'], d['job'], d['seeds']) == (i, name, seeds)
                and d['initial'] == parents[name]
                for i, (d, (name, seeds)) in enumerate(zip(devices, seeds_by_job.items(), strict=True)))
            and len({d['initial'] for d in devices}
                    | {v for d in devices for k in ('midpoints', 'endpoints') for v in d[k].values()}) == 10
            and all(a['openings'][lane][k] != b['openings'][lane][k]
                    for lane in base.LANES for k in ('rollout', 'actions', 'behavior'))
            and all(a['controls'][k] != b['controls'][k] for k in FINAL),
            'Changed parent, repeated checkpoint, unmatched opening or reused grid')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = sum(d['totals']['seconds'] for d in devices)
        count = sum(d['totals']['games'] for d in devices)
        decisions = sum(lane['decisions'] for d in devices for lane in d['training'].values())
        pooled = dict(games=count, gpu_seconds=seconds, games_per_gpu_hour=count*3600/seconds,
                      decisions=decisions, decisions_per_gpu_second=decisions/seconds)
    summary = []
    for x, y in zip(a['detail']['rows'], b['detail']['rows'], strict=True):
        require(all(x[k] == y[k] for k in ('update', 'seat', 'opponent', 'games')),
                'Unmatched warm evaluation comparisons')
        summary.append(dict(update=x['update'], seat=x['seat'], opponent=x['opponent'],
                            by_grid_pp=[x['pp'], y['pp']], mean_pp=(x['pp']+y['pp'])/2))
    return pooled, summary


def summarize(devices):
    parents = {name: warm_rate.PARENTS[seeds[0]]['checkpoint'] for name, seeds in SEEDS.items()}
    pooled, summary = paired_curves(devices, SEEDS, parents)
    return dict(devices=devices, pooled=pooled, summary=summary, games_per_arm={'16': 6912, '40': 17280},
                note='Additional updates after E428 lane 0. Each contrast is 1.5e-6 minus 3e-6. '
                     'Intervals pair development openings within each grid. No across-parent interval. '
                     'Pooled throughput excludes evaluation and restarted clocks. AdamW counts are '
                     'inferred from the parent and ordered backward passes. Each archive measures five '
                     'checkpoints and retains only the commitments for the other 76 updates.')


def report(attempt, controller=None):
    import warm_plan as plan
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([base.device(attempt, j, receipts[j['name']], i, pins, plan, spec,
                                  scripts=plan.SCRIPTS, coverage=coverage, window_check=window_results.terminal,
                                  matched=True, detail=partial(detail, slot=i)) for i, j in enumerate(jobs)])


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    p.add_argument('--controller', type=Path)
    args = p.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
