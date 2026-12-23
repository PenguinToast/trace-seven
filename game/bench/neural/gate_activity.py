"""E920. Locate sampled GPU activity on the wall clock of each crossover.

From the operator game directory run -IB bench/neural/gate_activity.py
TERMINAL_ATTEMPT. Requires the verified E851, E859, E900, E991, E1027, E1100 or E1148 terminal
receipts, both original archives and the completed device monitor.
With --capacity reuse the same gates to measure joint CPU demand and
the E876 critical path. The CPU counter belongs to the whole container.
For E1027 also report all four builder and verifier combinations.
For E1100 and E1148 report verifier activity in seven paired 32-round periods.
"""
import argparse
from bisect import bisect_left
from collections import defaultdict
from hashlib import sha256
import json
from math import fsum, isclose, isfinite
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_activity as activity
from checkpoint_window import regular
from dual_report import require


def course(root):
    if root == 'cloud-circuit-e851':
        import circuit_results as reader
        return reader, 'circuit', ('standard', 'large')
    if root == 'cloud-relay-e859':
        import relay_results as reader
        return reader, 'relay', ('carry', 'overlap')
    if root == 'cloud-stride-e900':
        import stride_results as reader
        return reader, 'stride', ('ordinary', 'direct')
    if root == 'cloud-cache-e1027':
        import cache_results as reader
        return reader, 'cache', ('control', 'cache')
    if root == 'cloud-grow-e1201':
        import grow_results as reader
        return reader, 'grow', ('standard', 'compact')
    if root in ('cloud-forkfirst-e1367', 'cloud-forksecond-e1367'):
        import fork_plan
        wave = fork_plan.ROOTS.index(root)
        return fork_plan.readers(wave), fork_plan.GROUPS[wave], ('standard', 'compact')
    if root == 'cloud-traverse-e1343':
        import traverse_results as reader
        return reader, 'traverse', ('standard', 'compact')
    if root == 'cloud-voyage-e1505':
        import voyage_results as reader
        return reader, 'voyage', ('standard', 'compact')
    if root == 'cloud-line-e1534':
        import line_results as reader
        return reader, 'line', ('standard', 'compact')
    if root == 'cloud-advance-e1442':
        import advance_results as reader
        return reader, 'advance', ('standard', 'compact')
    if root == 'cloud-summit-e1293':
        import summit_results as reader
        return reader, 'summit', ('standard', 'compact')
    if root == 'cloud-ascent-e1268':
        import ascent_results as reader
        return reader, 'ascent', ('standard', 'compact')
    if root == 'cloud-reach-e1239':
        import reach_results as reader
        return reader, 'reach', ('standard', 'compact')
    if root == 'cloud-sustain-e1148':
        import sustain_results as reader
        return reader, 'sustain', ('standard', 'compact')
    if root == 'cloud-sweep-e1100':
        import sweep_results as reader
        return reader, 'sweep', ('standard', 'compact')
    if root == 'cloud-credit-e991':
        import credit_results as reader
        return reader, 'credit', ('control', 'overlap')
    raise ValueError('Expected a sustained dual learner crossover')


def block_rounds(flag):
    # E1100 and E1148 treat the verifier as the primary crossover.
    return 16 if flag == 'compact' else 8


def windows(clock, blocks, flag, arms, trim):
    """Use coordinator saves, never the child clock or a poll timestamp."""
    events = [event for run in clock['runs'] for event in run['events'] if event['event'] == 'saved']
    saved = {e['index']: e['clock'] for e in events}
    require(len(events) == 480 and saved.keys() == set(range(480))
            and clock['start'] < saved[0] and saved[479] <= clock['end']
            and all(saved[i] < saved[i+1] for i in range(479)), 'Invalid coordinator times')
    rounds = block_rounds(flag)
    require([b['start'] for b in blocks] == list(range(16, 240, rounds)), 'Missing crossover rows')
    spans = {k: [] for k in arms}
    for b in blocks:
        j = 2*b['start']
        end = j + 2*rounds - 1
        a, z = (saved[j+1], saved[end-2]) if trim else (saved[j-1], saved[end])
        require(type(b[flag]) is bool and isclose(z-a, b['interior_s' if trim else 'seconds'], abs_tol=1e-6),
                'Clock and treatment disagree')
        spans[arms[int(b[flag])]].append((a, z))
    require(all(len(v) == len(blocks)//2 for v in spans.values()), 'Unbalanced post-warmup treatment')
    return spans


def classify(label):
    """Collapse a disjoint phase into one label without hiding simultaneous work."""
    names = set(label.split('+'))
    primary = bool({'wide', 'tail'} & names)
    if 'uncertain' in names:
        return 'uncertain'
    if 'ppo' in names:
        return 'ppo+play' if primary else 'ppo'
    if primary:
        return 'play'
    if 'stage' in names:
        return 'stage'
    if 'verify_credit' in names:
        return 'verify_credit'
    return 'other'


def intersect(parts, spans):
    """Split on both the phase and save boundaries. Intervals are half-open."""
    grouped = defaultdict(list)
    require(all(a < b for a, b, _ in parts)
            and all(x[1] == y[0] for x, y in zip(parts, parts[1:]))
            and all(a < b for a, b in spans)
            and all(x[1] <= y[0] for x, y in zip(spans, spans[1:])), 'Overlapping spans or missing phase')
    for lo, hi in spans:
        for start, stop, label in parts:
            if start >= hi:
                break
            if lo < stop:
                activity._add(grouped[classify(label)], max(lo, start), min(hi, stop))
    width = fsum(b-a for a, b in spans)
    require(isclose(width, fsum(b-a for group in grouped.values() for a, b in group), abs_tol=1e-6),
            'Incomplete clock partition')
    return grouped


def measure(polls, readings, spans):
    result = polls.measure(spans)
    positions = [k for a, b in spans for k in range(bisect_left(polls.times, a), bisect_left(polls.times, b))]
    require(len(positions) == len(set(positions)) == result['samples'], 'Repeated monitor reading')
    for field in ('memory_util_pct', 'memory_mib', 'power_w'):
        values = [readings[k][field] for k in positions]
        require(all(type(v) in (float, int) and isfinite(v) and v >= 0 for v in values)
                and (field != 'memory_util_pct' or all(v <= 100 for v in values)), 'Invalid GPU reading')
        result[field] = fmean(values) if values else None
    return result


def profile(polls, readings, parts, spans):
    whole = measure(polls, readings, spans)
    by_phase = {key: measure(polls, readings, v) for key, v in intersect(parts, spans).items()}
    for field in ('samples', 'seconds', 'zero_util_samples', 'unbracketed_s'):
        require(isclose(fsum(row[field] for row in by_phase.values()), whole[field], abs_tol=1e-5),
                'Double counted training time or polls')
    return dict(total=whole, phases=by_phase)


def cache_profiles(slot, blocks, grouped, aggregate, polls, readings, parts):
    """Split exact save windows by verifier, reconciling with each builder total."""
    import cache_factorial
    quartets = cache_factorial._index(slot, blocks)
    profiles = {}
    for cached, builder in enumerate(('control', 'cache')):
        keys = cache_factorial.CELLS[cached::2]
        # The two verifier assignments change order across consecutive
        # periods. Match each span by its original block start, never by
        # elapsed time, utilization, decision count or a fixed alternation.
        starts = {q[k]['start']: k for q in quartets for k in keys}
        order = [starts[b['start']] for b in blocks if b['cache'] == cached]
        by_mode = {k: [] for k in keys}
        for name, span in zip(order, grouped[builder], strict=True):
            by_mode[name].append(span)
        for name, spans in by_mode.items():
            require(len(spans) == 7, 'Unbalanced cache and verifier cells')
            profiles[name] = profile(polls, readings, parts, spans)
        for field in ('samples', 'seconds', 'zero_util_samples', 'unbracketed_s'):
            require(isclose(fsum(profiles[k]['total'][field] for k in keys),
                            aggregate[builder]['total'][field], abs_tol=1e-5),
                    'Lost save interval or poll across verifier cells')
    return profiles


def sweep_profiles(slot, blocks, grouped, aggregate, polls, readings, parts):
    """Compare the two verifier windows within each matched progress period."""
    import sweep_compare
    periods = []
    for i, pair in enumerate(sweep_compare._index(slot, blocks)):
        # _index enforces one span per mode per period, including the
        # reversed periods. Both span lists are in save order.
        row = dict(start=min(b['start'] for b in pair.values()))
        for mode, block in pair.items():
            span = grouped[mode][i]
            row[mode] = dict(start=block['start'], **profile(polls, readings, parts, [span]))
        a, b = (row[mode]['total']['busy_fraction'] for mode in ('standard', 'compact'))
        row['busy_delta_pp'] = None if a is None or b is None else 100*(b-a)
        periods.append(row)
    for mode, stats in aggregate.items():
        for field in ('samples', 'seconds', 'zero_util_samples', 'unbracketed_s'):
            require(isclose(fsum(row[mode]['total'][field] for row in periods),
                            stats['total'][field], abs_tol=1e-5),
                    'Lost save interval or poll across verifier periods')
    return periods


def blocks_for(reader, group, files, device, clock):
    if group == 'circuit':
        result = activity.pipe(files, device['slot'], 480, clock, False)
        require(result.get('blocks'), 'Unavailable pipe comparison')
        return result['blocks']
    gate = reader.worker.CROSSOVER
    name = device['job']
    evidence = {2*i+j: gate.verify_marker(json.loads(files[f'lane{j}/{i:04d}.ready.json']),
                                          name, f'lane{j}', i) for i in range(240) for j in range(2)}
    return gate.score_blocks(name, files, clock, evidence)


def report(attempt, *, capacity=False, frontier=False):
    require(attempt.resolve(strict=True) == attempt, 'Unexpected deployment path')
    reader, group, arms = course(attempt.parent.name)
    raw = regular(attempt/(group+'.verified.json')).read_bytes()
    proof = json.loads(raw)
    require(proof == json.loads(json.dumps(reader.report(attempt), allow_nan=False))
            and proof['pooled'] and proof['games'] == 414720, 'Expected uninterrupted verified pair')
    spec = reader.protocol()
    data = regular(attempt/'load.jsonl').read_bytes()
    deployment = json.loads(regular(attempt/'deployed.json').read_bytes())
    header, ticks, end = activity.monitor(data, deployment, spec.launch, attempt.name)
    devices, assignments = {}, []
    clocks, critical = [], {}
    if capacity:
        import actor_host_capacity as cost
    for device, clock, files in activity._devices(attempt, proof, spec):
        slot = device['slot']
        key = header['devices'][slot]
        anchor = clock['start'] + (header['start_unix']-clock['unix_start'])
        require(anchor <= clock['start'] < clock['end'] <= anchor+end, 'Training outside monitor')
        polls = activity.Polls(ticks, key, anchor, header['interval'])
        readings = [row['gpu'][key] for _, row in ticks]
        rows = list(activity.curve_phases.measurements(clock, files))
        if capacity:
            clocks.append((clock['start']-anchor, clock['end']-anchor))
            critical[device['job']] = cost.timing(clock, files, device['totals']['games'], phases=rows)
        overall = activity.phases(clock, rows, polls, device['totals'])
        parts = activity.partition(clock, rows)
        blocks = blocks_for(reader, group, files, device, clock)
        assignments.append([b[arms[1]] for b in blocks])
        result = devices[device['job']] = dict(slot=slot, overall=overall['training'])
        if group in ('credit', 'cache'):
            result['staging'] = reader.stage_profile(files, rows, blocks)
        if frontier:
            import stage_frontier
            require(group in ('relay', 'stride', 'credit', 'cache', 'sweep', 'sustain', 'grow', 'reach', 'ascent', 'summit', 'traverse', 'advance', 'voyage', 'line', 'forkfirst', 'forksecond'), 'Descriptor timing evidence required')
            result['frontier'] = stage_frontier.report(clock, files, rows, blocks, arms[1],
                                                       rounds=block_rounds(arms[1]))
        for trim, label in ((False, 'matched'), (True, 'interior')):
            spans = windows(clock, blocks, arms[1], arms, trim)
            result[label] = {name: profile(polls, readings, parts, segments) for name, segments in spans.items()}
            if group in ('sweep', 'sustain', 'grow', 'reach', 'ascent', 'summit', 'traverse', 'advance', 'voyage', 'line', 'forkfirst', 'forksecond'):
                result.setdefault('by_period', {})[label] = sweep_profiles(
                    slot, blocks, spans, result[label], polls, readings, parts)
            if group == 'cache':
                result.setdefault('by_configuration', {})[label] = cache_profiles(
                    slot, blocks, spans, result[label], polls, readings, parts)
    require(len(assignments) == 2 and all(a != b for a, b in zip(*assignments, strict=True)),
            'Devices do not have complementary assignments')
    result = dict(devices=devices, monitor=sha256(data).hexdigest(), verified=sha256(raw).hexdigest(),
                  note='Phase labels describe overlaps with the coordinator windows. '
                       'GPU busy and memory activity are point samples, not achieved compute or bandwidth.')
    if capacity:
        require(sum(d['games'] for d in critical.values()) == proof['games'], 'Inconsistent total games')
        result.update(cpu=cost.host(header, ticks, clocks, proof['games']), timing=critical,
                      goal_per_gpu=cost.GOAL, capacity_note=(
                          'All training, audit and concurrent container work on both devices. '
                          'Bounds assume aligned monitor and gate clocks. No per-arm CPU attribution. '
                          'The quota ceiling assumes constant CPU seconds per game. The gate model fixes '
                          'contention and scales durations including waits. These are separate sensitivities.'))
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--capacity', action='store_true')
    parser.add_argument('--frontier', action='store_true', help='Model the second arm on matched save intervals')
    args = parser.parse_args()
    print(json.dumps(report(args.attempt.absolute(), capacity=args.capacity, frontier=args.frontier), allow_nan=False))
