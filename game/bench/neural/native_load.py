"""Measure audited native training after dual_pair_report verifies both devices."""
import json
from math import fsum, isclose, isfinite
from statistics import median

from native_dispatch import dispatch
from training_phases import bounded, joint_load, overlap


def intervals(times, checks):
    """native_s ends when primary choices are saved. Combine everything else before staging.

    Early credit is physically inside verification and accounted for in
    credit_s. Only their sum with rollout_s puts us back on the wall clock.
    """
    phases = []
    for t, c in zip(times, checks, strict=True):
        native = c['native_s']
        if not (0 < native <= t['rollout_s'] and
                isclose(t['total_s'], t['rollout_s'] + t['credit_s'] + t['staging_s']
                        + sum(t['epochs_s']) + t['save_s'], rel_tol=1e-12)):
            raise ValueError('Inconsistent native rollout or credit timing')
        phases.extend([('native', native), ('remaining', t['rollout_s'] + t['credit_s'] - native),
                       ('stage', t['staging_s']), ('ppo', sum(t['epochs_s'])), ('save', t['save_s'])])
    return phases


def capture(files, stamps, slot, i, result):
    records = [json.loads(row) for row in files[f'{i}.log'].splitlines()]
    checks = [r for r in records if 'verified' in r]
    times = [r for r in records if 'total_s' in r]
    arenas = [r['arena'] for r in records if 'arena' in r]
    if result['replayed'] or result['disputed'] or len(arenas) != len(times):
        raise ValueError('Expected one direct native rollout per update')
    start, end = stamps[f'{i}/args.json'], stamps[f'{i}.log']
    block = dict(start=start, end=end)
    if end - start > result['process']['seconds']:
        raise ValueError('Archive times exceed process lifetime')
    phases = intervals(times, checks)
    spans = bounded(block, phases, {'native', 'ppo'})
    if len(spans) != 2 * len(times):
        raise ValueError('Archive times leave ambiguous update boundaries')
    sizes = []
    for j, (a, c) in enumerate(zip(arenas, checks, strict=True)):
        moves = json.loads(files[f'{i}/{j:04d}.choices.json'])
        slots = json.loads(files[f'{i}/{j:04d}.json'])['parallel']
        calls = dispatch([len(seq) for seq in moves], slots)
        if (a['workers'] != 1 or a['parallel'] != slots or a['games'] != len(moves)
                or (len(calls), max(calls), sum(calls)) != (a['batches'], a['max_batch'], a['neural_steps'])
                or not 0 < a['seconds'] <= c['native_s'] + .00005):
            raise ValueError('Queue reconstruction differs from primary actor')
        sizes.extend(calls)
    counters = {}
    for k in ('seconds', 'read_s', 'pack_s', 'inference_s', 'sample_record_s', 'upload_bytes', 'readback_bytes'):
        values = [a[k] for a in arenas]
        if not all(type(v) in (int, float) and isfinite(v) and v >= 0 for v in values):
            raise ValueError('Invalid actor cost')
        counters[k] = sum(values)
    return dict(slot=slot, index=i, mode=result['mode'], block=block, spans=spans, sizes=sizes,
                slack_s=end-start-fsum(s for _, s in phases), arena=counters)


def offsets(captures):
    """E182 timing projection only. Preserve both ordered four-update processes and their gap.

    Each observed span is the guaranteed interior. Adding the entire
    unobserved time on each side gives the envelope of all possible spans.
    A shift changes neither the duration of a kernel nor the CPU pressure
    in the trace. No speedup can be inferred from the overlap alone.
    """
    def collisions(shifts, outer):
        slots = [[], []]
        for c in captures:
            slot = c['slot']
            slack = c['slack_s'] if outer else 0.
            for s in c['spans']:
                if s['phase'] == 'native':
                    slots[slot].append((s['start'] + shifts[slot] - slack, s['end'] + shifts[slot] + slack))
        return fsum(max(0., min(b, d) - max(a, c)) for a, b in slots[0] for c, d in slots[1])

    finish = [max(c['block']['end'] for c in captures if c['slot'] == slot) for slot in (0, 1)]
    rows = []
    for shifts in ((0, 0), (18, 0), (0, 18)):
        extra = max(t + d for t, d in zip(finish, shifts)) - max(finish)
        rows.append(dict(delay_s=shifts, extra_wall_s=extra, native_overlap_min_s=collisions(shifts, False),
                         native_overlap_max_s=collisions(shifts, True)))
    return rows


def measure(path, captures):
    if ([(c['slot'], c['index']) for c in captures] != [(0, 0), (0, 1), (1, 0), (1, 1)]
            or any(a['block']['end'] > b['block']['start'] for a, b in zip(captures[::2], captures[1::2]))
            or any(c['sizes'] != captures[0]['sizes'] for c in captures)):
        raise ValueError('Inconsistent paired rollout order or dispatch')
    all_blocks, pieces = [], []
    for c in captures:
        slot = c['slot']
        name = f"{slot}-{c['index']}"
        all_blocks.append(dict(name=name, slot=slot, blocks=[c['block']]))
        for j, span in enumerate(c['spans']):
            pieces.append(dict(name=f'{name}-{j}', slot=slot, blocks=[span]))
    labels = ('native', 'ppo')
    result = overlap(path, all_blocks, pieces, labels)
    # Also keep one device's known phase when the other is between phases,
    # but require the other device to be within a measured training command.
    slots = []
    for slot in (0, 1):
        other = [b for b in all_blocks if b['slot'] != slot]
        phases = {}
        for label in labels:
            selected = [e for e in pieces if e['slot'] == slot and e['blocks'][0]['phase'] == label]
            load = joint_load(path, other + selected)
            phases[label] = dict(samples=load['samples'], gpu=load['gpu'][slot])
        slots.append(phases)
    sizes = captures[0]['sizes']
    small = [s for s in sizes if s < 64]
    result['slots'] = slots
    result['fixed_duration_projection'] = offsets(captures)
    result['dispatch'] = dict(calls=len(sizes), rows=sum(sizes), mean=sum(sizes)/len(sizes),
                              median=median(sizes), below64_calls=len(small), below64_rows=sum(small))
    # Opposite orders put different modes on each device at a given time.
    # Attribute the sampled activity to the run first, then to its phases.
    # The other slot must be in *some* training block at the same instant.
    result['runs'] = []
    for c, block in zip(captures, all_blocks, strict=True):
        slot = c['slot']
        other = [b for b in all_blocks if b['slot'] != slot]
        activity = {}
        for phase in ('training', *labels):
            selected = [block] if phase == 'training' else [
                dict(slot=slot, blocks=[span]) for span in c['spans'] if span['phase'] == phase]
            load = joint_load(path, other + selected)
            activity[phase] = dict(samples=load['samples'], sampled_s=load['sampled_s'],
                                   gpu=load['gpu'][slot])
        run = {k: c[k] for k in ('slot', 'index', 'mode', 'block', 'slack_s', 'arena')}
        result['runs'].append(dict(run, activity=activity))
    for slot in (0, 1):
        for phase in ('training', *labels):
            expected = result['total'] if phase == 'training' else slots[slot][phase]
            n = sum(r['activity'][phase]['samples'] for r in result['runs'] if r['slot'] == slot)
            if n != expected['samples']:
                raise ValueError('Incomplete activity attribution across training modes')
    return result
