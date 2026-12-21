"""E991. Authenticate the two E900 continuations per GPU and time host staging.

Use credit_results.py ATTEMPT [--progress] in the operator game directory.
The direct verifier, two passes, and optimizer histories remain fixed in
both arms. A restart preserves learning evidence but ends clock comparison.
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
import circuit_activity
import circuit_results as prior
import credit_live_plan as plan
from credit_rule import LANES, MID, ROUNDS, SEEDS, WORKLOADS, require
import credit_window as window
import queue_credit_stage as worker
from span_window import _bind


def protocol():
    require(plan.TARGET.name == 'cloud-credit-e991' and (ROUNDS, MID) == (240, 120)
            and tuple(SEEDS) == worker.CROSSOVER.jobs == window.NAMES == ('credit-a', 'credit-b')
            and SEEDS == {'credit-a': (1487, 1489), 'credit-b': (1493, 1499)}
            and set(WORKLOADS) == {f'{job}-{j}' for job in SEEDS for j in (0, 1)}
            and len(set(WORKLOADS.values())) == 4
            and all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
            'Missing sealed E991 inputs')
    return replace(prior.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=ROUNDS,
                   arms={lane: {} for lane in LANES}, seeds=SEEDS, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


_inputs = _bind(prior._inputs, plan=plan, protocol=protocol)
_review = _bind(prior._review, plan=plan, WORKLOADS=WORKLOADS, SEEDS=SEEDS, worker=worker)
progress = _bind(prior.progress, _inputs=_inputs, _review=_review)
_training = _bind(prior._training, protocol=protocol)
_device = partial(_bind(prior._device, window=window, _review=_review, worker=worker, _training=_training, plan=plan),
                  compare=True)
_checked = _bind(prior.report, _inputs=_inputs, protocol=protocol, _device=_device)


def compare(groups):
    """Charge repaired games and the ordinary post-repair stage to their assigned blocks."""
    rows = [[dict(row, large=row['overlap']) for row in group] for group in groups]
    require(all([row['start'] for row in group] == list(range(16, ROUNDS, 8)) for group in rows)
            and all(type(row['repairs']) is int and 0 <= row['repairs'] <= 16
                    and type(row['joined']) is int
                    and row['joined'] == (16-row['repairs'] if row['overlap'] else 0)
                    for group in rows for row in group), 'Incomplete staging blocks or missing repair')
    scores = circuit_activity._contrast(rows)
    for before, after in (('standard', 'control'), ('large', 'overlap')):
        selected = [row for group in rows for row in group if row['overlap'] is (after == 'overlap')]
        scores[after] = dict(scores.pop(before), repaired_updates=sum(r['repairs'] for r in selected),
                             joined_updates=sum(r['joined'] for r in selected))
    scores['overlap_faster_pairs'] = scores.pop('large_faster_pairs')
    return scores


def stage_profile(files, phases, blocks):
    """Attribute child timers to updates, independently of measured save-to-save throughput."""
    require(len(phases) == 2*ROUNDS and [b['start'] for b in blocks] == list(range(16, ROUNDS, 8)),
            'Incomplete staging measurement')
    summary = {}
    for arm in ('control', 'overlap'):
        selected = [b for b in blocks if b['overlap'] is (arm == 'overlap')]
        rows, submitted, joined = [], [], []
        for block in selected:
            for i in range(block['start'], block['start']+8):
                for slot, lane in enumerate(LANES):
                    # curve_phases.measurements yields all updates for each slot in turn.
                    rows.append(phases[slot*ROUNDS+i])
                    marker = json.loads(files[f'{lane}/{i:04d}.ready.json'])
                    proof = marker['credit_stage']
                    require((proof is not None) is block['overlap'], 'Mixed credit worker assignment')
                    if proof is not None:
                        if proof['submitted']:
                            submitted.append(proof['timing'])
                        if proof['joined']:
                            joined.append(proof['timing'])
        require(len(rows) == 224 and len(joined) == sum(b['joined'] for b in selected),
                'Unbalanced staging measurements')
        totals = {k: fsum(r[k] for r in rows) for k in ('staging_ex_wait', 'after_gate_low', 'after_gate_high',
                                                      'credit', 'audit_tail', 'learner_wait', 'native_ex_wait', 'ppo')}
        summary[arm] = dict(updates=len(rows), child_seconds=totals)
        if arm == 'overlap':
            summary[arm].update(submitted=len(submitted), joined=len(joined),
                                discarded=len(submitted)-len(joined), skipped=len(rows)-len(submitted),
                                submit_s=fsum(t['submit_s'] for t in submitted),
                                **{k: fsum(t[k] for t in joined) for k in ('join_s', 'worker_s', 'worker_cpu_s')})
    return summary


def report(attempt, controller=None):
    result = _checked(attempt, controller)
    devices = result['devices']
    groups = [device.pop('blocks') for device in devices]
    result['staging'] = None
    if result['pooled'] is not None:
        require(len(groups) == 2 and all(groups), 'Expected both staging clocks')
        result['staging'] = compare(groups)
        for device, group in zip(devices, groups, strict=True):
            device['staging'] = compare([group])
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    print(json.dumps((progress if args.progress else report)(args.attempt), allow_nan=False))
