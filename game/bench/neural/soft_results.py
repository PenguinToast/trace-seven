"""Read an E484 paired critic experiment without deserializing checkpoints."""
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
from mix_results import matched_summary
from ordered_curve_results import coverage
import ordered_learner
from queue_soft import verify_passes
import soft_overlay
import soft_plan as plan
from tail_results import contrasts
import window_results


def protocol():
    require(plan.ROUNDS == 40 and list(plan.SEEDS.items()) == [('soft-a', (683, 683)), ('soft-b', (691, 691))]
            and plan.TREATMENT == {'soft-a': 1, 'soft-b': 0}
            and all(plan.WORKLOADS[k+'-0'] == plan.WORKLOADS[k+'-1'] for k in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2
            and all(plan.SCRIPTS[name] == sha for name, sha in soft_overlay.SCRIPTS.items())
            and digest(Path(ordered_learner.__file__).read_bytes().replace(b'\r\n', b'\n'))
            == plan.SCRIPTS['ordered_learner.py'], 'Changed critic experiment or PPO coverage')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def recipe(spec, name):
    # The generic evidence reader reconstructs the entire native argv and
    # saved config from these flags independently of the child wrapper.
    return replace(spec, arms={lane: {'critic_loss': 'soft'} if i == plan.TREATMENT[name] else {}
                               for i, lane in enumerate(base.LANES)})


def training(files, slot, rounds):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Different chance schedules')
    results = {}
    for lane_id, lane in enumerate(base.LANES):
        soft = lane_id != slot
        count, mse = 0, []
        for i in range(rounds):
            log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
            require(log[-4]['iteration'] == i, 'Wrong critic update')
            count += verify_passes(log, soft)
            mse.append([row['ppo']['value_mse'] for row in log[-3:-1]])
        results['soft' if soft else 'control'] = dict(lane=lane, minibatches=count, value_mse=mse)
    return results


def detail(files, panels, *, slot):
    rows = list(contrasts(panels, base.LANES[slot], base.LANES[1-slot]))
    for row in rows:
        row['soft'] = row.pop('tail')
        row['soft_caps'] = row.pop('tail_caps')
    return dict(training=training(files, slot, plan.ROUNDS), rows=rows)


def report(attempt, controller=None):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    devices = [base.device(attempt, j, receipts[j['name']], i, pins, plan, recipe(spec, j['name']),
                           scripts=plan.SCRIPTS, coverage=coverage, window_check=window_results.terminal,
                           matched=True, detail=partial(detail, slot=i)) for i, j in enumerate(jobs)]
    return matched_summary(devices, spec.seeds,
                           'Soft loss minus ordinary signed MSE. Both arms report signed MSE. '
                           'Intervals cluster by opening within each development grid. '
                           'Training excludes panels. No pooled timing after a restart.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
