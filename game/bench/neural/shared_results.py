"""E721. Verify every shared and dense PPO update before comparing strength and time.

Use shared_results.py ATTEMPT after both terminal archives arrive. Report per-lane
costs separately from elapsed device time because rollout and learning overlap.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import shared_rule
import shared_epoch
import group_clock
import group_results
import phase_weight_results as paired
from scorecard import SIDES
import span_parents
from span_results import GROUPS
from tail_results import contrasts
import shared_plan as plan


def protocol(*, study=plan, root=group_clock.SHARED):
    require(plan.adapter is shared_rule and plan.FIELD == plan.ENABLED == plan.LABEL == 'shared'
            and list(plan.SEEDS.items()) == [('shared-a', (1091, 1091)), ('shared-b', (1093, 1093))]
            and shared_rule.PARENTS == {'shared-'+k: span_parents.PARENTS['span-'+k] for k in 'ab'}
            and digest(Path(shared_epoch.__file__).read_bytes().replace(b'\r\n', b'\n'))
            == plan.SCRIPTS['shared_epoch.py'], 'Unexpected learner, assignments or verifier')
    return paired.protocol(study=study, root=root, prefix='shared')


def training(files, seed, lane, enabled):
    layouts = []
    def check(log, expected):
        # grouped_report has verified both passes, including restored prefixes.
        timer = log[-1]
        require(expected['shared'] is enabled and (timer['ordered_ppo']['fallback'] == 'shared') is enabled,
                'Swapped shared learner')
        if enabled:
            layouts.append(timer['shared'])

    result = group_results.training(files, seed, lane, .003, adapter=shared_rule, check=check)
    if enabled:
        totals = {k: sum(r[k] for r in layouts) for k in
                  ('projected', 'dense', 'readout', 'eligible', 'dynamic', 'captures', 'capture_host_s')}
        result['layout'] = dict(totals, projection_fraction=totals['projected']/totals['dense'])
    return result


def gate_times(study):
    # curve_results.device has already checked the monotonic clock and tied
    # each event to its marker. Staging includes waiting for the other lane.
    if study['resumed']:
        return None
    result = {}
    for run in study['clock']['runs']:
        events = run['events']
        starts, saves = events[2::4], events[3::4]
        require(len(starts) == len(saves) == plan.ROUNDS, 'Missing timing boundaries')
        result[f"lane{run['slot']}"] = dict(wait_s=sum(e['wait_s'] for e in starts),
                                           occupied_s=sum(b['clock']-a['clock']
                                                          for a, b in zip(starts, saves, strict=True)))
    return result


def detail(files, panels, *, slot):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched shared schedules')
    name = tuple(plan.SEEDS)[slot]
    seed = plan.SEEDS[name][0]
    control, shared = base.LANES[slot], base.LANES[1-slot]
    arms = dict(control=training(files, seed, control, False), shared=training(files, seed, shared, True))
    rows = list(contrasts(panels, control, shared))
    for row in rows:
        row['shared'] = row.pop('tail')
        row['shared_caps'] = row.pop('tail_caps')
    new, old = (panels[lane+'-40'][1] for lane in (shared, control))
    families = {s: {k: family_effects(new, old, s, rivals) for k, rivals in GROUPS.items()} for s in SIDES}
    return dict(parent=shared_rule.PARENTS[name], training=arms, rows=rows, families=families,
                gates=gate_times(json.loads(files['study.json'])))


def cost(device):
    if device['resumed']:
        return None
    rates = {}
    for key, arm in device['detail']['training'].items():
        lane = arm['lane']
        checked = device['coverage'][lane]
        choices = device['training'][lane]['decisions']
        seconds = checked['ppo_s']
        gates = device['detail']['gates'][lane]
        staged = seconds + checked['staging_s'] - gates['wait_s']
        occupied = gates['occupied_s']
        require(choices > 0 and 0 < seconds <= min(staged, occupied), 'Missing PPO timing')
        rates[key] = dict(choices=choices, ppo_s=seconds, including_stage_s=staged,
                          ppo_choices_s=choices/seconds, including_stage_choices_s=choices/staged,
                          exclusive_choices_s=choices/occupied, **gates)
    return dict(arms=rates, **{k+'_speedup': rates['shared'][k]/rates['control'][k]
                               for k in ('ppo_choices_s', 'including_stage_choices_s', 'exclusive_choices_s')})


def report(attempt, controller=None):
    if attempt.parent.name == group_clock.SHARED_RETRY:
        import shared_retry_plan as study
    else:
        study = plan
    spec = protocol(study=study, root=attempt.parent.name)
    result = group_results.grouped_report(attempt, controller, study, spec, detail,
                                           'Shared encoder minus ordinary PPO. Device throughput covers both '
                                           'learners. Per-arm timing excludes the learning queue wait. The exclusive '
                                           'interval runs from learner admission through the saved checkpoint.')
    for device in result['devices']:
        device['learner_cost'] = cost(device)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
