"""E549. Verify both entropy forks, all matched development results and grouped clocks.

Run python -IB bench/neural/group_results.py ATTEMPT after terminal uploads.
The operator never deserializes the worker's model or optimizer.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from math import isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import group_clock
import group_entropy as entropy
import heads_replicates as heads
import ordered_learner
from ordered_curve_results import coverage
from scorecard import SIDES
from span_results import GROUPS
from tail_results import contrasts
from warm_results import paired_curves
from window_results import terminal


SEEDS = {'group-a': (827, 827), 'group-b': (829, 829)}
METRICS = ('entropy', 'behavior_kl', 'clip_fraction')


def protocol():
    import group_plan as plan
    require(plan.TARGET.name == group_clock.ROOT and plan.ROUNDS == 40
            and list(plan.SEEDS.items()) == list(SEEDS.items()) and SEEDS == entropy.SEEDS
            and plan.TREATMENT == entropy.TREATMENT == {'group-a': 1, 'group-b': 0}
            and plan.PARENTS == {k: entropy.PARENTS[k]['checkpoint'] for k in SEEDS}
            and (entropy.BASE, entropy.CONTROL, entropy.HIGH) == (3e-6, .003, .009)
            and set(plan.WORKLOADS) == {f'{name}-{i}' for name in SEEDS for i in (0, 1)}
            and all(plan.WORKLOADS[name+'-0'] == plan.WORKLOADS[name+'-1'] for name in SEEDS)
            and len({*plan.WORKLOADS.values(), *(p['workload'] for p in entropy.PARENTS.values())}) == 4,
            'Wrong entropy schedules, seeds or arm assignments')
    for module, name in [(entropy, 'warm_rate.py'), (ordered_learner, 'ordered_learner.py'),
                         (plan.source.span_parents, 'span_parents.py')]:
        require(digest(Path(module.__file__).read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[name],
                'Changed exploration verification code')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def training(files, seed, lane, coefficient, *, adapter=entropy, check=None):
    expected = adapter.assignment(seed, lane, digest(files[lane+'-workload.json']))
    require(expected['entropy'] == coefficient, 'Swapped entropy arms')
    age = expected['parent']['adam_steps']
    steps, metrics = {'0': age}, []
    for i in range(40):
        log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
        timer = log[-1]
        require(timer.get('warm_rate') == expected and timer.get('effective_lr') == 3e-6
                and timer.get('effective_entropy') == coefficient and timer.get('ppo_no_prefill') is True
                and not any({'warm_rate', 'effective_entropy'} & item.keys() for item in log[:-1]),
                'Changed optimizer, parent or entropy bonus')
        if check:
            check(log, expected)
        age += sum(p['backward'] for p in timer['ordered_ppo']['passes'])
        if i+1 in (16, 40):
            steps[str(i+1)] = age
        epoch = log[-2]['ppo']
        require(epoch['choices'] == log[-4]['decisions'] > 0 and all(isfinite(epoch[k]) for k in METRICS)
                and epoch['entropy'] >= 0 and 0 <= epoch['clip_fraction'] <= 1, 'Invalid second epoch metrics')
        metrics.append(epoch)
    slices = {}
    for start, end in [(0, 16), (16, 40)]:
        phase = metrics[start:end]
        count = sum(p['choices'] for p in phase)
        slices[str(end)] = {k: sum(p['choices']*p[k] for p in phase)/count for k in METRICS}
        slices[str(end)]['choices'] = count
    return dict(lane=lane, seed=seed, coefficient=coefficient, adam_steps=steps, epoch2=slices)


def detail(files, panels, *, slot):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched exploration schedules')
    name = tuple(SEEDS)[slot]
    seed = SEEDS[name][0]
    control, high = base.LANES[slot], base.LANES[1-slot]
    arms = dict(control=training(files, seed, control, .003), high=training(files, seed, high, .009))
    rows = list(contrasts(panels, control, high))
    for row in rows:
        row['high'] = row.pop('tail')
        row['high_caps'] = row.pop('tail_caps')
    new, old = (panels[lane+'-40'][1] for lane in (high, control))
    families = {s: {k: family_effects(new, old, s, GROUPS[k]) for k in ('hard', 'medium+guarded')} for s in SIDES}
    return dict(parent=entropy.PARENTS[name], training=arms, rows=rows, families=families)


def report(attempt, controller=None):
    import group_plan as plan
    return grouped_report(attempt, controller, plan, protocol(), detail, 'Higher exploration bonus .009 minus .003.')


def grouped_report(attempt, controller, plan, spec, inspect, note):
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    shared = spec.root in group_clock.SHARED_ROOTS or spec.root in group_clock.EARLY_ROOTS
    checked_passes = partial(coverage, shared=True) if shared else coverage
    devices = [base.device(attempt, j, receipts[j['name']], i, pins, plan, spec, grouped=True,
                           scripts=plan.SCRIPTS, coverage=checked_passes, window_check=terminal,
                           matched=True, detail=partial(inspect, slot=i)) for i, j in enumerate(jobs)]
    pooled, summary = paired_curves(devices, plan.SEEDS, plan.PARENTS)
    if pooled is not None:
        elapsed = sum(d['totals']['through_panels_s'] for d in devices)
        require(pooled['games'] == 69120, 'Incomplete exposure')
        pooled.update(through_panels_gpu_seconds=elapsed, through_panels_games_h=pooled['games']*3600/elapsed,
                      through_panels_voluntary_s=pooled['decisions']/elapsed)
    return dict(devices=devices, pooled=pooled, summary=summary, games_per_arm={'16': 6912, '40': 17280},
                note=note+' Each parent uses its own development grid. '
                     'The epoch 2 diagnostics weight per-update log means by voluntary choices. '
                     'Through-panel times include startup and the last exit. Resumed runs omit timing.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
