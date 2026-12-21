"""E1027. Verify four E991 continuations and time the Rust board cache.

Use cache_results.py ATTEMPT [--progress] from the operator game directory.
Both arms use one background builder, the direct referee and two passes.
Only uninterrupted clocks qualify for throughput comparison.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from math import fsum
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_gate
import cache_plan as plan
from cache_rule import LANES, MID, ROUNDS, SEEDS, WORKLOADS, require
import cache_window as window
import circuit_activity
import circuit_results as prior
import queue_cache_stage as worker
from span_window import _bind


ARMS = ('control', 'cache')


def protocol():
    require(plan.TARGET.name == 'cloud-cache-e1027' and (ROUNDS, MID) == (240, 120)
            and tuple(SEEDS) == worker.CROSSOVER.jobs == window.NAMES == ('cache-a', 'cache-b')
            and SEEDS == {'cache-a': (1549, 1553), 'cache-b': (1559, 1567)}
            and set(WORKLOADS) == {f'{job}-{j}' for job in SEEDS for j in (0, 1)}
            and len(set(WORKLOADS.values())) == 4
            and all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
            'Missing sealed E1027 inputs')
    return replace(prior.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=ROUNDS,
                   arms={lane: {} for lane in LANES}, seeds=SEEDS, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


# Reuse the full proof of audits, action tapes, Adam ages, two passes,
# sparse commitments and checkpoint identities, including on resume.
_inputs = _bind(prior._inputs, plan=plan, protocol=protocol)
_review = _bind(prior._review, plan=plan, WORKLOADS=WORKLOADS, SEEDS=SEEDS, worker=worker)
progress = _bind(prior.progress, _inputs=_inputs, _review=_review)
_training = _bind(prior._training, protocol=protocol)
_device = partial(_bind(prior._device, window=window, _review=_review, worker=worker, _training=_training, plan=plan),
                  compare=True)
_checked = _bind(prior.report, _inputs=_inputs, protocol=protocol, _device=_device)


def _schedule(blocks, device):
    require([b['start'] for b in blocks] == list(range(16, ROUNDS, 8)), 'Incomplete cache crossover')
    # On a single device the first measured assignment identifies its order.
    if device is None:
        device = int(blocks[0]['cache'] is True)
    require(all(b['cache'] is cache_gate.assigned(device, b['start'])
                and type(b['repairs']) is type(b['joined']) is int
                and 0 <= b['repairs'] <= 16 and b['joined'] == 16-b['repairs']
                for b in blocks), 'Wrong cache assignment or repair accounting')
    return device


def compare(groups):
    """Include every skipped and discarded build in its assigned save window."""
    require(len(groups) in (1, 2), 'Expected one or both cache clocks')
    for device, group in enumerate(groups):
        _schedule(group, device if len(groups) == 2 else None)
    scores = circuit_activity._contrast([[dict(b, large=b['cache']) for b in group] for group in groups])
    for index, key in enumerate(('standard', 'large')):
        selected = [b for group in groups for b in group if b['cache'] is bool(index)]
        scores[ARMS[index]] = dict(scores.pop(key), repaired_updates=sum(b['repairs'] for b in selected),
                                   joined_updates=sum(b['joined'] for b in selected))
    scores['cache_faster_pairs'] = scores.pop('large_faster_pairs')
    return scores


def stage_profile(files, phases, blocks):
    """Separate worker CPU cost from overlapped learner time on both arms."""
    require(len(phases) == 2*ROUNDS, 'Incomplete staging timers')
    device = _schedule(blocks, None)
    job = window.NAMES[device]
    summary = {}
    for index, arm in enumerate(ARMS):
        rows, submitted, joined = [], [], []
        for b in blocks:
            if b['cache'] is not bool(index):
                continue
            before = len(joined)
            for i in range(b['start'], b['start']+8):
                for slot, lane in enumerate(LANES):
                    # curve_phases.measurements yields all iterations of lane 0 first.
                    rows.append(phases[slot*ROUNDS+i])
                    marker = json.loads(files[f'{lane}/{i:04d}.ready.json'])
                    proof = worker.CROSSOVER.verify_marker(marker, job, lane, i)['credit_stage']
                    if proof['submitted']:
                        submitted.append(proof['timing'])
                    if proof['joined']:
                        joined.append(proof['timing'])
            require(len(joined)-before == b['joined'], 'Wrong cache joins in measured block')
        require(len(rows) == 224, 'Unbalanced staging measurements')
        totals = {k: fsum(r[k] for r in rows) for k in ('staging_ex_wait', 'after_gate_low', 'after_gate_high',
                  'credit', 'audit_tail', 'learner_wait', 'native_ex_wait', 'recovery', 'ppo', 'save')}
        summary[arm] = dict(updates=len(rows), child_seconds=totals,
                            submitted=len(submitted), joined=len(joined), discarded=len(submitted)-len(joined),
                            skipped=len(rows)-len(submitted), submit_s=fsum(t['submit_s'] for t in submitted),
                            **{k: fsum(t[k] for t in joined) for k in ('join_s', 'worker_s', 'worker_cpu_s')})
    return summary


def report(attempt, controller=None):
    result = _checked(attempt, controller)
    devices = result['devices']
    groups = [device.pop('blocks') for device in devices]
    result['staging'] = result['factorial'] = None
    if result['pooled'] is not None:
        require(len(groups) == 2 and all(groups), 'Expected both cache clocks')
        import cache_factorial
        result['staging'] = compare(groups)
        result['factorial'] = cache_factorial.report(groups)
        for device, group in zip(devices, groups, strict=True):
            device['staging'] = compare([group])
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    print(json.dumps((progress if args.progress else report)(args.attempt), allow_nan=False))
