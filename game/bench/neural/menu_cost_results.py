"""E803. Verify the menu cost comparison and its score transfer crossover.

From game/ run menu_cost_results.py ATTEMPT after both final uploads.
Use only the verified archive receipts and logs. Never deserialize weights.
"""
import argparse
import json
from math import fsum, isfinite, sqrt
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import group_clock
import group_results
from mechanics_results import costs
import menu_cost_plan as plan
import menu_cost_rule
import phase_weight_results as paired
from queue_menu_cost import verify_log
from readback_crossover import Crossover
from scorecard import SIDES
import shared_epoch
import shared_results
import span_parents
from span_results import GROUPS
from tail_results import contrasts


def protocol():
    require(plan.adapter is menu_cost_rule and plan.FIELD == plan.LABEL == 'cost'
            and plan.ENABLED == 'regularized'
            and list(plan.SEEDS.items()) == [('cost-a', (1277, 1277)), ('cost-b', (1279, 1279))]
            and menu_cost_rule.PARENTS == {'cost-'+k: span_parents.PARENTS['span-'+k] for k in 'ab'}
            and plan.CROSSOVER == Crossover(tuple(plan.SEEDS), baseline_credit=True)
            and set(plan.WORKLOADS.values()).isdisjoint(plan.original.WORKLOADS.values())
            and digest(Path(shared_epoch.__file__).read_bytes().replace(b'\r\n', b'\n'))
            == plan.SCRIPTS['shared_epoch.py'], 'Unexpected menu cost assignment or verifier')
    return paired.protocol(study=plan, root=group_clock.MENU_COST, prefix='cost')


def training(files, name, lane, enabled):
    receipts = []

    def check(log, expected):
        require(expected['regularized'] is enabled and len(log) >= 4
                and not any('cost' in r for r in (*log[:-4], *log[-3:])), 'Misplaced menu cost evidence')
        verify_log(log, enabled)
        plan.CROSSOVER.verify_marker(log, name, lane, len(receipts))
        receipts.append(log[-4]['cost'])

    result = group_results.training(files, plan.SEEDS[name][0], lane, .003, adapter=menu_cost_rule, check=check)
    summary = {}
    for side in SIDES:
        rows = [r[side] for r in receipts]
        totals = {k: sum(r[k] for r in rows) for k in
                  ('rows', 'choices', 'changed', 'returns_changed', 'base2', 'change2', 'cost', 'net')}
        require((totals['changed'] + totals['returns_changed'] > 0) == enabled,
                'Missing or unexpected menu cost transformation')
        totals['ratio'] = sqrt(totals['change2']/totals['base2']) if totals['base2'] else 0.
        summary[side] = totals
    return dict(result, regularized=enabled, cost=summary, max_update_net_p95=max(r['net_p95'] for r in receipts))


def rates(blocks):
    """Pool games and elapsed seconds, never an average of individual block rates."""
    summary = {}
    for key, mode in [('blocking', False), ('pinned', True)]:
        rows = [r for r in blocks if r['pinned'] is mode]
        require(rows and all(r['games'] == 8*432 and isfinite(r['seconds']) and r['seconds'] > 0 for r in rows),
                'Invalid score readback timing')
        games, elapsed = sum(r['games'] for r in rows), fsum(r['seconds'] for r in rows)
        summary[key] = dict(games=games, seconds=elapsed, games_s=games/elapsed, games_h=3600*games/elapsed)
    require(summary['blocking']['games'] == summary['pinned']['games'] == len(blocks)*4*432,
            'Unbalanced score readback exposure')
    return dict(summary, rate_ratio=summary['pinned']['games_s']/summary['blocking']['games_s'])


def detail(files, panels, *, slot):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched menu cost schedules')
    name = tuple(plan.SEEDS)[slot]
    control, regularized = base.LANES[slot], base.LANES[plan.TREATMENT[name]]
    arms = dict(control=training(files, name, control, False),
                regularized=training(files, name, regularized, True))
    rows = list(contrasts(panels, control, regularized))
    for row in rows:
        row['regularized'] = row.pop('tail')
        row['regularized_caps'] = row.pop('tail_caps')
    new, old = (panels[lane+'-40'][1] for lane in (regularized, control))
    families = {s: {k: family_effects(new, old, s, rivals) for k, rivals in GROUPS.items()} for s in SIDES}
    study = json.loads(files['study.json'])
    readback = None
    if not study['resumed']:
        blocks = plan.CROSSOVER.blocks(name, files, study['clock'])
        readback = dict(blocks=blocks, **rates(blocks))
    return dict(parent=menu_cost_rule.PARENTS[name], training=arms, rows=rows, families=families,
                gates=shared_results.gate_times(study), readback=readback)


def report(attempt, controller=None):
    result = group_results.grouped_report(
        attempt, controller, plan, protocol(), detail,
        'Regularized minus ordinary credit. Both lanes use shared PPO. '
        'The score readback crossover excludes updates 0 through 7. Rates include both learners per GPU.')
    for device in result['devices']:
        device['learner_cost'] = costs(device)
    if result['pooled'] is not None:
        result['pooled']['readback'] = rates([r for d in result['devices'] for r in d['detail']['readback']['blocks']])
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
