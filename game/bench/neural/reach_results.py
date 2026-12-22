"""E1239. Verify the Reach training clocks and two verifier assignments.

Run reach_results.py ATTEMPT [--progress] from the trusted operator.
Keep any restarted course in strength reports, outside clock contrasts.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_results as prior
import queue_reach as worker
from span_window import _bind
from sweep_compare import compare
import reach_plan as plan
from reach_rule import LANES, MID, ROUNDS, SEEDS, WORKLOADS, require
import reach_window as window


def protocol():
    require(plan.TARGET.name == 'cloud-reach-e1239' and (ROUNDS, MID) == (240, 120)
            and tuple(SEEDS) == worker.CROSSOVER.jobs == window.NAMES == ('reach-a', 'reach-b')
            and SEEDS == {'reach-a': (1787, 1789), 'reach-b': (1801, 1811)}
            and set(WORKLOADS) == {f'{job}-{j}' for job in SEEDS for j in (0, 1)}
            and len(set(WORKLOADS.values())) == 4
            and all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
            'Missing sealed E1239 inputs')
    return replace(prior.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=ROUNDS,
                   arms={lane: {} for lane in LANES}, seeds=SEEDS, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


_inputs = _bind(prior._inputs, plan=plan, protocol=protocol)
_review = _bind(prior._review, plan=plan, WORKLOADS=WORKLOADS, SEEDS=SEEDS, worker=worker)
progress = _bind(prior.progress, _inputs=_inputs, _review=_review)
_training = _bind(prior._training, protocol=protocol)
_device = partial(_bind(prior._device, window=window, _review=_review, worker=worker, _training=_training,
                        plan=plan), compare=True)
_checked = _bind(prior.report, _inputs=_inputs, protocol=protocol, _device=_device)


def report(attempt, controller=None):
    result = _checked(attempt, controller)
    blocks = [device.pop('blocks') for device in result['devices']]
    result['verifier'] = compare(blocks) if result['pooled'] is not None else None
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    print(json.dumps((progress if args.progress else report)(args.attempt), allow_nan=False))
