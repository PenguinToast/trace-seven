"""Attribute dual-GPU monitor samples only to unambiguous training intervals."""
from itertools import product
import json
import math
from math import fsum, isfinite

from gpu_load import METRICS, _aggregate


def width_windows(logs, block):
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
    floor = [max(s - err, 0.) for _, s, err in phases]
    return bounded(block, [(p[0], s) for p, s in zip(phases, floor, strict=True)], {'rollout', 'ppo'})


def bounded(block, phases, include):
    """Keep only the guaranteed interior given lower bounds on ordered, disjoint durations."""
    start, end = block['start'], block['end']
    floor = [s for _, s in phases]
    if not floor or any(type(s) not in (int, float) or not isfinite(s) or s < 0 for s in floor):
        raise ValueError('Expected finite nonnegative phase durations')
    if not (isfinite(start) and isfinite(end) and 0 < start < end and fsum(floor) <= end - start):
        raise ValueError('Inconsistent training clocks')
    result = []
    for i, (phase, _) in enumerate(phases):
        first = end - fsum(floor[i:])
        last = start + fsum(floor[:i+1])
        if phase in include and first < last:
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
    return overlap(path, all_blocks, pieces, ('rollout', 'ppo'))


def overlap(path, all_blocks, pieces, labels):
    if {e['slot'] for e in all_blocks} != {0, 1}:
        raise ValueError('Need at least one terminal archive per device')
    # joint_load requires both jobs active, a full sampling interval at
    # either end and a continuous run of polls for CPU deltas.
    total = joint_load(path, all_blocks)
    parts = {}
    for phases in product(labels, repeat=2):
        subset = [e for e in pieces if e['blocks'][0]['phase'] == phases[e['slot']]]
        parts['/'.join(phases)] = joint_load(path, subset)
    unknown = total['samples'] - sum(g['samples'] for g in parts.values())
    if unknown < 0 or not total['samples']:
        raise ValueError('Invalid simultaneous sample coverage')
    return dict(total=total, phases=parts, unclassified=unknown)


def _seconds(x):
    if type(x) not in (int, float) or not math.isfinite(x) or x <= 0:
        raise ValueError('Expected positive finite seconds')
    return x


def joint_load(path, jobs):
    """Intersect worker time with both training envelopes. Leave gaps in place."""
    return _timed_load(path, jobs, None)


def slot_load(path, jobs, slot, *, interior=False):
    """Use one GPU regardless of the other. Optionally exclude a poll at each boundary."""
    if slot not in (0, 1):
        raise ValueError('Expected a dual GPU slot')
    return _timed_load(path, [j for j in jobs if j['slot'] == slot], slot, interior=interior)


def phase_load(path, trial, slot, events):
    """Attribute interior samples after the scheduling reader has verified both timelines."""
    offset = trial['unix_start'] - trial['start']
    spans = []
    for run in trial['runs']:
        rows = run[events]
        for i in range(0, len(rows), 4):
            r, c, p, s = [row['clock'] for row in rows[i:i+4]]
            spans.extend(((r, c, 'rollout'), (p, s, 'learning')))
    edges = sorted({t for a, b, _ in spans for t in (a, b)})
    groups = {}
    for a, b in zip(edges, edges[1:]):
        active = [kind for left, right, kind in spans if left <= a and b <= right]
        if not active:
            continue
        if len(set(active)) != len(active):
            raise ValueError('Overlapping work of the same kind')
        kind = 'both' if len(active) == 2 else active[0]
        groups.setdefault(kind, []).append(dict(start=offset+a, end=offset+b))
    return {kind: _timed_load(path, [dict(slot=slot, blocks=blocks)], slot, interior=True)
            for kind, blocks in groups.items()}


def _windows(jobs):
    """A job can pause for several evaluation panels between training blocks."""
    for job in jobs:
        if not job['blocks']:
            raise ValueError('Expected training blocks')
        start = end = None
        for block in job['blocks']:
            left, right = _seconds(block['start']), _seconds(block['end'])
            if left >= right or (end is not None and left < end):
                raise ValueError('Invalid training block order')
            # Adjacent commands form one continuous window. A gap of any
            # length must break the CPU delta, even between consecutive polls.
            if left != end:
                if end is not None:
                    yield job['slot'], start, end
                start = left
            end = right
        yield job['slot'], start, end


def _timed_load(path, jobs, slot, *, interior=False):
    windows = list(_windows(jobs))
    with path.open(encoding='utf8') as f:
        header = json.loads(next(f))
        rows = [json.loads(line) for line in f if line.endswith('\n')]
    ids = header['devices']
    interval = _seconds(header['interval'])
    # The header's wall clock is emitted after the monotonic epoch.
    elapsed = header.get('t', 0.)
    if type(elapsed) not in (float, int) or not math.isfinite(elapsed) or elapsed < 0:
        raise ValueError('Invalid monitor clock anchor')
    start = _seconds(header['start_unix']) - elapsed
    identities = [row['identity'] for row in rows if 'identity' in row]
    if (not header['gated'] or len(set(ids)) != 2 or ids != sorted(ids)
            or len(identities) != 1 or set(identities[0]) != set(ids)
            or any(identities[0][uid]['uuid'] != uid for uid in ids)):
        raise ValueError('Expected the dual controller GPU order and one stable assignment')
    samples = []
    previous = elapsed
    window = None
    for row in rows:
        if 'gpu' not in row and 'error' not in row:
            continue
        t = row['t']
        if not math.isfinite(t) or t < 0 or t <= previous:
            raise ValueError('Nonmonotone device samples')
        previous = t
        # Trial totals keep boundary polls. Phase attribution excludes
        # one monitor interval at both edges to avoid straddling a switch.
        when = start + t
        margin = interval if slot is None or interior else 0
        inside = [(i, device) for i, (device, left, right) in enumerate(windows)
                  if left + margin <= when < right - margin]
        expected = {0, 1} if slot is None else {slot}
        if len(inside) != len(expected) or {device for _, device in inside} != expected or 'error' in row:
            samples.append({})
            continue
        if window != inside:
            samples.append({})
            window = inside
        if (set(row['gpu']) != set(ids) or len(row['busy']) != 2
                or any(type(active) is not bool for active in row['busy'])
                or any(set(r) != set(METRICS) or type(r['util_pct']) not in (int, float)
                       or not 0 <= r['util_pct'] <= 100 for r in row['gpu'].values())):
            raise ValueError('Invalid simultaneous GPU readings')
        samples.append(row if slot is None or row['busy'][slot] else {})
    if slot is not None:
        device = ids[slot]
        stats = _aggregate(samples, [device], interval, False)
        return dict(slot=slot, samples=stats['samples'], sampled_s=stats['sampled_s'], gpu=stats['gpu'][device])
    summary = _aggregate(samples, ids, interval, True)
    # A slot is assigned by sorted device UUID, independently of nvidia-smi index.
    summary['gpu'] = [summary['gpu'][uid] for uid in ids]
    return summary
