"""Attribute dual-GPU monitor samples only to unambiguous training intervals."""
from itertools import product
from math import fsum, isfinite

from critic_throughput import joint_load


def windows(logs, block):
    """Bound each phase independently of the timing of startup, logs or other gaps.

    The pinned Width learner times rollout, resident staging plus PPO, then
    save, in that order. Each logged duration is rounded. For an interval
    known to contain those phases, even if *all* slack precedes a given
    phase it must have begun by end - remaining minimum durations. Even
    if no slack precedes it, it cannot have finished before start + elapsed
    minimum durations. Empty intersections provide no usable samples.
    """
    phases = []
    for row in logs:
        if 'ordinary_finishes' in row:
            phases.append(('rollout', row['rollout_seconds'], .005))
        if 'iteration_seconds' in row:
            phases.extend([('ppo', row['ppo_seconds'], .0005), ('save', row['save_seconds'], .0005)])
    if (not phases or len(phases) % 3 or [p for p, _, _ in phases] != ['rollout', 'ppo', 'save'] * (len(phases)//3)
            or any(type(s) not in (int, float) or not isfinite(s) or s < 0 for _, s, _ in phases)):
        raise ValueError('Invalid Width rollout and learner clocks')
    start, end = block['start'], block['end']
    floor = [max(s - err, 0.) for _, s, err in phases]
    if not (isfinite(start) and isfinite(end) and 0 < start < end and fsum(floor) <= end - start):
        raise ValueError('Inconsistent Width command clocks')
    result = []
    for i, (phase, _, _) in enumerate(phases):
        first = end - fsum(floor[i:])
        last = start + fsum(floor[:i+1])
        if phase != 'save' and first < last:
            result.append(dict(phase=phase, start=first, end=last))
    return result


def simultaneous(path, slots, trials, measured):
    """Only count pairs of completed trials. Keep the two slot directions distinct."""
    all_blocks, pieces = [], []
    for trial in trials:
        name = trial['name']
        slot = slots[name]
        for i, block in enumerate(trial['training']['blocks']):
            all_blocks.append(dict(name=f'{name}-{i}', slot=slot, blocks=[block]))
        for i, span in enumerate(measured[name]):
            pieces.append(dict(name=f'{name}-{i}', slot=slot, blocks=[span]))
    if {e['slot'] for e in all_blocks} != {0, 1}:
        raise ValueError('Need at least one terminal archive per device')
    # joint_load requires both jobs active, a full sampling interval at
    # either end and a continuous run of polls for CPU deltas.
    total = joint_load(path, all_blocks)
    parts = {}
    for phases in product(('rollout', 'ppo'), repeat=2):
        subset = [e for e in pieces if e['blocks'][0]['phase'] == phases[e['slot']]]
        parts['/'.join(phases)] = joint_load(path, subset)
    unknown = total['samples'] - sum(g['samples'] for g in parts.values())
    if unknown < 0 or not total['samples']:
        raise ValueError('Invalid simultaneous sample coverage')
    return dict(total=total, phases=parts, unclassified=unknown)
