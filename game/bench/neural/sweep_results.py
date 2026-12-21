"""E1100. Verify the sustained training clocks and two verifier assignments.

Run sweep_results.py ATTEMPT [--progress] from the trusted operator.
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
import queue_sweep as worker
from span_window import _bind
from sweep_compare import compare
import sweep_plan as plan
from sweep_rule import LANES, MID, ROUNDS, SEEDS, WORKLOADS, require
import sweep_window as window


def protocol():
    require(plan.TARGET.name == 'cloud-sweep-e1100' and (ROUNDS, MID) == (240, 120)
            and tuple(SEEDS) == worker.CROSSOVER.jobs == window.NAMES == ('sweep-a', 'sweep-b')
            and SEEDS == {'sweep-a': (1601, 1607), 'sweep-b': (1609, 1613)}
            and set(WORKLOADS) == {f'{job}-{j}' for job in SEEDS for j in (0, 1)}
            and len(set(WORKLOADS.values())) == 4
            and all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
            'Missing sealed E1100 inputs')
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
