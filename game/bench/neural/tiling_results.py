"""E599. Compare a shifted second recurrent pass to two ordinary passes.

Read both terminal development archives without loading model or optimizer tensors.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import require
import end_tiling
import group_clock
import group_results
import ordered_learner
import phase_weight_results as paired
from scorecard import SIDES
import span_parents
from span_results import GROUPS
from tail_results import contrasts
import tiling_plan as plan


def protocol():
    require(plan.adapter is end_tiling and (plan.FIELD, plan.ENABLED, plan.LABEL) == ('tiling', 'shifted', 'tiling')
            and list(plan.SEEDS.items()) == [('tiling-a', (863, 863)), ('tiling-b', (877, 877))]
            and end_tiling.PARENTS == {'tiling-'+k: span_parents.PARENTS['span-'+k] for k in 'ab'},
            'Unexpected tiling seeds, parents or fields')
    return paired.protocol(study=plan, root=group_clock.TILING, prefix='tiling')


def training(files, seed, lane, shifted):
    totals = dict.fromkeys(('observations', 'sequences', 'blocks', 'moved'), 0)
    opening = {}

    def check(log, expected):
        ordered = ordered_learner.verify(log)
        row = log[-1].get('tiling')
        require(expected['shifted'] is shifted and isinstance(row, dict)
                and not any('tiling' in item for item in log[:-1]), 'Wrong tiling assignment')
        end_tiling.verify(row, shifted, ordered['observations'])
        require(row['sequences'] == 2*log[-4]['games'] and all(
            row['blocks']*16 == epoch['ppo']['padding']['steps']['allocated'] for epoch in log[-3:-1]),
            'Tiling differs from the seat count or allocated PPO steps')
        if not opening:
            # Both layouts are computed before choosing which one to use.
            opening.update({k: v for k, v in row.items() if k not in ('shifted', 'applied')})
            opening['epoch1'] = log[-3]['ppo']
        for key in totals:
            totals[key] += row[key]

    result = group_results.training(files, seed, lane, .003, adapter=end_tiling, check=check)
    require(totals['moved'] > 0, 'No second-pass boundaries would move')
    return dict(result, shifted=shifted, opening=opening, totals=totals)


def detail(files, panels, *, slot):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched tiling schedules')
    name = tuple(plan.SEEDS)[slot]
    seed = plan.SEEDS[name][0]
    control, shifted = base.LANES[slot], base.LANES[1-slot]
    arms = dict(control=training(files, seed, control, False), shifted=training(files, seed, shifted, True))
    require(arms['control']['opening'] == arms['shifted']['opening'],
            'Changed opening layouts or first PPO pass')
    rows = list(contrasts(panels, control, shifted))
    for row in rows:
        row['shifted'] = row.pop('tail')
        row['shifted_caps'] = row.pop('tail_caps')
    new, old = (panels[lane+'-40'][1] for lane in (shifted, control))
    families = {s: {k: family_effects(new, old, s, rivals) for k, rivals in GROUPS.items()} for s in SIDES}
    return dict(parent=end_tiling.PARENTS[name], training=arms, rows=rows, families=families)


def report(attempt, controller=None):
    return group_results.grouped_report(attempt, controller, plan, protocol(), detail,
                                        'Shifted second pass minus ordinary PPO. Moved counts are potential '
                                        'changes in both arms and apply only to the shifted arm.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
