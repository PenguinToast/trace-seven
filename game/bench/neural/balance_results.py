"""E786. Verify matched shared PPO with and without seat scaling.

From game/ use balance_results.py ATTEMPT after both terminal uploads.
Read only the sealed schedules, clocks, receipts and evaluation panels.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import group_clock
import group_results
import balance_plan as plan
import balance_rule
from mechanics_results import costs
from queue_balance import verify_log
import phase_weight_results as paired
from scorecard import SIDES
import shared_epoch
import shared_results
import span_parents
from span_results import GROUPS
from tail_results import contrasts


def protocol():
    require(plan.adapter is balance_rule and plan.FIELD == plan.LABEL == 'balance' and plan.ENABLED == 'balanced'
            and list(plan.SEEDS.items()) == [('balance-a', (1249, 1249)), ('balance-b', (1259, 1259))]
            and balance_rule.PARENTS == {'balance-'+k: span_parents.PARENTS['span-'+k] for k in 'ab'}
            and set(plan.WORKLOADS.values()).isdisjoint(plan.original.WORKLOADS.values())
            and digest(Path(shared_epoch.__file__).read_bytes().replace(b'\r\n', b'\n'))
            == plan.SCRIPTS['shared_epoch.py'], 'Unexpected balance assignment or shared verifier')
    return paired.protocol(study=plan, root=group_clock.BALANCE, prefix='balance')


def training(files, seed, lane, enabled):
    receipts = []
    def check(log, expected):
        require(expected['balanced'] is enabled and len(log) >= 4
                and not any('balance' in r for r in (*log[:-4], *log[-3:])), 'Misplaced balance evidence')
        verify_log(log, enabled)
        update = log[-4]
        require(update['games'] == 432 and all(len(bytes.fromhex(update[k])) == 32
                for k in ('baseline_behavior_sha256', 'behavior_sha256')), 'Incomplete balance inputs')
        receipts.append(update['balance'])

    result = group_results.training(files, seed, lane, .003, adapter=balance_rule, check=check)
    summary = {}
    for side in SIDES:
        rows = [r[side] for r in receipts]
        scales = [row['scale'] for row in rows]
        summary[side] = dict(low=min(scales), high=max(scales), mean=sum(scales)/len(scales),
                             **{k: sum(r[k] for r in rows) for k in ('choices', 'changed', 'before', 'after')})
        require((summary[side]['changed'] > 0) == enabled, 'Missing or unexpected seat transformation')
    return dict(result, balanced=enabled, scaling=summary)


def detail(files, panels, *, slot):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched balance schedules')
    name = tuple(plan.SEEDS)[slot]
    seed = plan.SEEDS[name][0]
    control, balanced = base.LANES[slot], base.LANES[plan.TREATMENT[name]]
    arms = dict(control=training(files, seed, control, False), balanced=training(files, seed, balanced, True))
    rows = list(contrasts(panels, control, balanced))
    for row in rows:
        row['balanced'] = row.pop('tail')
        row['balanced_caps'] = row.pop('tail_caps')
    new, old = (panels[lane+'-40'][1] for lane in (balanced, control))
    families = {s: {k: family_effects(new, old, s, rivals) for k, rivals in GROUPS.items()} for s in SIDES}
    return dict(parent=balance_rule.PARENTS[name], training=arms, rows=rows, families=families,
                gates=shared_results.gate_times(json.loads(files['study.json'])))


def report(attempt, controller=None):
    result = group_results.grouped_report(
        attempt, controller, plan, protocol(), detail,
        'Balanced actor credit minus ordinary credit. Both lanes use shared PPO. '
        'GPU throughput counts both learners. Per-arm occupancy excludes the learning queue wait.')
    for device in result['devices']:
        device['learner_cost'] = costs(device)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
