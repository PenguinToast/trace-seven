"""E556. Inspect both matched forks and verify all phase receipts before scoring."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import group_clock
import group_results
import ordered_learner
import phase_actor as actor
import phase_weight_plan as plan
from scorecard import SIDES
from span_results import GROUPS
import span_parents
from tail_results import contrasts


def protocol():
    require(plan.TARGET.name == group_clock.PHASE and plan.ROUNDS == 40
            and list(plan.SEEDS.items()) == list(actor.SEEDS.items())
            and plan.TREATMENT == actor.TREATMENT == {'phase-a': 1, 'phase-b': 0}
            and plan.PARENTS == {k: actor.PARENTS[k]['checkpoint'] for k in plan.SEEDS}
            and set(plan.WORKLOADS) == {f'{k}-{i}' for k in plan.SEEDS for i in (0, 1)}
            and all(plan.WORKLOADS[k+'-0'] == plan.WORKLOADS[k+'-1'] for k in plan.SEEDS)
            and len({*plan.WORKLOADS.values(), *(p['workload'] for p in actor.PARENTS.values())}) == 4,
            'Changed phase protocol')
    for module, name in [(actor, 'phase_actor.py'), (ordered_learner, 'ordered_learner.py'),
                         (span_parents, 'span_parents.py')]:
        require(digest(Path(module.__file__).read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[name],
                'Changed phase verification code')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def training(files, seed, lane, enabled):
    receipts = []

    def check(log, expected):
        row = log[-1]['phase_weights']
        require(expected['phase_weight'] is enabled and not any('phase_weights' in s for s in log[:-1]),
                'Wrong phase assignment')
        actor.verify(row, enabled, log[-4]['decisions'])
        receipts.append(row)

    result = group_results.training(files, seed, lane, .003, adapter=actor, check=check)
    first = {k: receipts[0][k] for k in ('base', 'weighted', 'seats')}
    totals = [{k: sum(r['seats'][i][k] for r in receipts) for k in ('main', 'other', 'main_sq',
                                                                    'other_sq', 'weighted_sq')} for i in (0, 1)]
    require(all(min(row.values()) > 0 for row in totals), 'Missing main or other credit')
    return dict(result, reweighted=enabled, opening=first, totals=totals)


def detail(files, panels, *, slot):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched phase schedules')
    name = tuple(plan.SEEDS)[slot]
    seed = plan.SEEDS[name][0]
    control, weighted = base.LANES[slot], base.LANES[1-slot]
    arms = dict(control=training(files, seed, control, False), weighted=training(files, seed, weighted, True))
    require(arms['control']['opening'] == arms['weighted']['opening'], 'Changed opening or counterfactual')
    rows = list(contrasts(panels, control, weighted))
    for row in rows:
        row['weighted'] = row.pop('tail')
        row['weighted_caps'] = row.pop('tail_caps')
    new, old = (panels[lane+'-40'][1] for lane in (weighted, control))
    families = {s: {k: family_effects(new, old, s, GROUPS[k]) for k in ('hard', 'medium+guarded')} for s in SIDES}
    return dict(parent=actor.PARENTS[name], training=arms, rows=rows, families=families)


def report(attempt, controller=None):
    return group_results.grouped_report(attempt, controller, plan, protocol(), detail,
                                        'Fixed E555 main-phase actor weights minus ordinary PPO.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
