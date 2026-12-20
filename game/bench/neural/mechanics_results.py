"""E770. Verify matched shared PPO with and without mechanics supervision.

From game/ use mechanics_results.py ATTEMPT after both terminal uploads.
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
import mechanics_plan as plan
import mechanics_rule
import phase_weight_results as paired
from scorecard import SIDES
import shared_epoch
import shared_results
import span_parents
from span_results import GROUPS
from tail_results import contrasts


def protocol():
    require(plan.adapter is mechanics_rule and plan.FIELD == plan.ENABLED == plan.LABEL == 'mechanics'
            and list(plan.SEEDS.items()) == [('mechanics-a', (1217, 1217)), ('mechanics-b', (1223, 1223))]
            and mechanics_rule.PARENTS == {'mechanics-'+k: span_parents.PARENTS['span-'+k] for k in 'ab'}
            and set(plan.WORKLOADS.values()).isdisjoint(plan.original.WORKLOADS.values())
            and digest(Path(shared_epoch.__file__).read_bytes().replace(b'\r\n', b'\n'))
            == plan.SCRIPTS['shared_epoch.py'], 'Unexpected mechanics assignment or shared verifier')
    return paired.protocol(study=plan, root=group_clock.MECHANICS, prefix='mechanics')


def verify_update(log, expected, weight):
    timer = log[-1]
    require(expected['shared'] is True and timer['ordered_ppo']['fallback'] == 'shared'
            and timer['shared']['enabled'] is True and expected['mechanics'] == weight
            and type(timer.get('effective_mechanics')) is float and timer['effective_mechanics'] == weight
            and not any('effective_mechanics' in r for r in log[:-1]), 'Wrong mechanics treatment')
    for entry in log[-3:-1]:
        epoch = entry['ppo']
        # The sealed learner logs the weight only for non-default PPO.
        value = epoch.get('mechanics_weight', .2)
        require(type(value) is float and value == weight and 'change_loss' in epoch,
                'Wrong mechanics weight in PPO pass')


def training(files, seed, lane, weight):
    """The grouped reader also verifies both passes and CUDA layouts for every update."""
    epochs = []

    def check(log, expected):
        verify_update(log, expected, weight)
        epochs.append(log[-2]['ppo'])

    result = group_results.training(files, seed, lane, .003, adapter=mechanics_rule, check=check)
    for start, end in ((0, 16), (16, 40)):
        row = result['epoch2'][str(end)]
        for key in ('change_loss', 'value_mse'):
            row[key] = sum(e['choices']*e[key] for e in epochs[start:end])/row['choices']
    return dict(result, mechanics=weight)


def detail(files, panels, *, slot):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched mechanics schedules')
    name = tuple(plan.SEEDS)[slot]
    seed = plan.SEEDS[name][0]
    control, without = base.LANES[slot], base.LANES[plan.TREATMENT[name]]
    arms = dict(control=training(files, seed, control, .2), without=training(files, seed, without, 0.))
    rows = list(contrasts(panels, control, without))
    for row in rows:
        row['without'] = row.pop('tail')
        row['without_caps'] = row.pop('tail_caps')
    new, old = (panels[lane+'-40'][1] for lane in (without, control))
    families = {s: {k: family_effects(new, old, s, rivals) for k, rivals in GROUPS.items()} for s in SIDES}
    return dict(parent=mechanics_rule.PARENTS[name], training=arms, rows=rows, families=families,
                gates=shared_results.gate_times(json.loads(files['study.json'])))


def costs(device):
    """Per-arm resource occupancy. Only the coordinator measures games per GPU-hour."""
    if device['resumed']:
        return None
    result = {}
    for key, arm in device['detail']['training'].items():
        lane = arm['lane']
        checked = device['coverage'][lane]
        gates = device['detail']['gates'][lane]
        choices = device['training'][lane]['decisions']
        ppo, stage = checked['ppo_s'], checked['staging_s'] - gates['wait_s']
        require(choices > 0 and 0 < ppo <= gates['occupied_s'] and stage >= 0, 'Missing PPO timing')
        result[key] = dict(lane=lane, choices=choices, ppo_s=ppo, staging_ex_wait_s=stage,
                           ppo_choices_s=choices/ppo, exclusive_choices_s=choices/gates['occupied_s'], **gates)
    return result


def report(attempt, controller=None):
    result = group_results.grouped_report(
        attempt, controller, plan, protocol(), detail,
        'Without mechanics supervision (0.0) minus control (0.2). Both lanes use shared PPO. '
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
