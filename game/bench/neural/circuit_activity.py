"""E851. Read training clocks and GPU polls without touching a device or loading weights.

From game/ run python -IB bench/neural/circuit_activity.py ATTEMPT.
Requires the local verified report, terminal archives, deployment and load.jsonl.
The same early-handoff phase analysis works on E849's grouped run.
"""
import argparse
from bisect import bisect_left
from collections import Counter, defaultdict
import json
from math import fsum, isclose, isfinite
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_overlap import partition
from circuit_gate import large_pipe
import circuit_results
import curve_phases
from dual_report import digest, require
import group_clock
import heads_replicates as heads
import snapshot_delta as archive


def _markers(path, sha, job, rounds):
    """The terminal receipt pins all bytes. Retain just the small clock evidence."""
    prefix = job['outputs'][0]+'/'
    keep = {'study.json', *(f'lane{slot}/{i:04d}.ready.json' for slot in (0, 1) for i in range(rounds))}
    files, source = {}, {}
    with archive._input(path, source=source) as stream:
        require(source['source_sha256'] == sha, 'Changed terminal archive')
        for _ in range(8192):
            block = archive._read(stream, 512)
            if block == bytes(512):
                break
            m, _ = archive._header(stream, block)
            require(stream.tell()+m.size <= 8 << 30, 'Oversized activity input')
            key = m.name.removeprefix(prefix)
            if m.name.startswith(prefix) and key in keep:
                require(key not in files and 0 < m.size <= (8 if key == 'study.json' else 1) << 20,
                        'Invalid activity evidence')
                files[key] = archive._read(stream, m.size)
            else:
                archive._copy(stream, m.size)
            require(not any(archive._read(stream, -m.size % 512)), 'Invalid tar padding')
        else:
            raise ValueError('Too many archive members')
    require(files.keys() == keep, 'Missing clock evidence')
    return files


def _devices(attempt, verified, spec):
    if spec.root == group_clock.FRONTIER:
        yield from curve_phases.verified_devices(attempt, verified)
        return
    jobs, _ = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    for slot, (job, device) in enumerate(zip(jobs, verified['devices'], strict=True)):
        name = job['name']
        require(device['job'] == name and device['slot'] == slot and device['archive'] == receipts[name],
                'Changed activity assignment')
        files = _markers(attempt/(name+'.tar.gz'), receipts[name], job, spec.rounds)
        study = json.loads(files['study.json'])
        runs = device['training']
        totals = circuit_results._clock(files, runs, study)
        require(study['resumed'] is device['resumed'] and totals == device['totals']
                and all(runs[k]['wall_s'] == v['wall_s'] for k, v in study['performance'].items()),
                'Changed circuit activity clock')
        yield device, study['clock'], files
        del files


def _number(v):
    return type(v) in (float, int) and isfinite(v) and v >= 0


def monitor(raw, deployment, launch, attempt):
    header, identity, *trace, end = map(json.loads, raw.splitlines())
    ids = header['devices']
    info = identity['identity']
    require(deployment == dict(key=launch, devices=ids, attempt=attempt)
            and len(ids) == len(set(ids)) == 2 and info.keys() == set(ids)
            and len({info[k]['uuid'] for k in ids}) == 2
            and header['interval'] == 2 and _number(header['start_unix'])
            and end['end'] == 'stop' and _number(end['t']) and trace,
            'Wrong deployment, monitor or poll cadence')
    previous = -1
    ticks = []
    for i, row in enumerate(trace):
        require(_number(row['t']) and previous < row['t'] <= end['t'], 'Invalid monitor time')
        previous = row['t']
        if 'error' in row:
            require('gpu' not in row and row['error'] != 'GPU assignment changed', 'Changed GPU assignment')
            continue
        require(row['gpu'].keys() == set(ids) and all(
            _number(g['util_pct']) and g['util_pct'] <= 100 for g in row['gpu'].values()),
            'Missing GPU or invalid utilization')
        ticks.append((i, row))
    require(len(ticks) >= 2, 'Insufficient GPU polls')
    return header, ticks, end['t']


class Polls:
    """Keep point readings distinct from coverage between consecutive polls."""
    def __init__(self, ticks, key, anchor, interval):
        self.times = [anchor+r['t'] for _, r in ticks]
        self.util = [r['gpu'][key]['util_pct'] for _, r in ticks]
        self.covered = [j == i+1 and b['t']-a['t'] < 2*interval
                        for (i, a), (j, b) in zip(ticks, ticks[1:])]

    def measure(self, spans):
        values, interior = [], []
        seconds = bracketed = 0.
        for lo, hi in spans:
            seconds += hi-lo
            a, b = bisect_left(self.times, lo), bisect_left(self.times, hi)
            values.extend(self.util[a:b])
            interior.extend(self.util[i] for i in range(a, b)
                            if min(self.times[i]-lo, hi-self.times[i]) >= 1)
            for i in range(max(0, a-1), min(b, len(self.covered))):
                if self.covered[i]:
                    bracketed += min(hi, self.times[i+1])-max(lo, self.times[i])
        return dict(seconds=seconds, unbracketed_s=max(0., seconds-bracketed),
                    samples=len(values), zero_util_samples=values.count(0),
                    busy_fraction=fmean(values)/100 if values else None,
                    interior_samples=len(interior),
                    interior_busy_fraction=fmean(interior)/100 if interior else None)


def _add(spans, a, b):
    if spans and a == spans[-1][1]:
        spans[-1] = (spans[-1][0], b)
    else:
        spans.append((a, b))


def phases(clock, rows, polls, totals):
    """Charge each wall interval once, even across an early collector handoff."""
    exclusive, tasks = defaultdict(list), defaultdict(list)
    for a, b, label in partition(clock, rows):
        _add(exclusive[label], a, b)
        names = set(label.split('+'))
        if names & {'wide', 'tail'}:
            names.add('primary')
        for name in names:
            _add(tasks[name], a, b)
    training = polls.measure([(clock['start'], clock['end'])])
    wall = {k: polls.measure(v) for k, v in sorted(exclusive.items())}
    overlap = fsum(v['seconds'] for k, v in wall.items() if {'wide', 'tail'} <= set(k.split('+')))
    require(isclose(fsum(v['seconds'] for v in wall.values()), totals['seconds'])
            and isclose(overlap, totals['handoff']['tail_overlap_s'], abs_tol=1e-6)
            and sum(v['samples'] for v in wall.values()) == training['samples']
            and isclose(fsum(v['unbracketed_s'] for v in wall.values()), training['unbracketed_s'], abs_tol=1e-5),
            'Inconsistent wall partition or tail overlap')
    # These are summed child timers. They include work concurrent with the
    # other learner. They must never be added to the exclusive wall partition.
    timers = {key: fsum(row[key] for row in rows) for key in (
        'rollout_ex_wait', 'native_ex_wait', 'recovery', 'audit_tail', 'credit', 'staging_ex_wait',
        'rollout_wait', 'learner_wait', 'ppo', 'save')}
    return dict(training=training, exclusive=wall, tasks={k: polls.measure(v) for k, v in sorted(tasks.items())},
                learner_seconds=timers)


def receive(files):
    """Only sampled primary rollouts, including engine startup and the terminal frame."""
    sampled, data, elapsed, batches = 0, 0, 0., 0
    parts = {}
    for key in files:
        if not key.startswith(('lane0/', 'lane1/')) or not key.endswith('.ready.json'):
            continue
        record = json.loads(files[key])
        upload = record['upload']
        if upload['iteration'] % 8:
            require('receive_clock' not in record, 'Unexpected receive sample')
            continue
        clock = record['receive_clock']
        arena = upload['arena']
        require(clock.keys() <= {'header', 'body', 'bytes', 'drain_hashes', 'on_complete', '_requests'}
                and clock['header']['calls'] == clock['body']['calls'] == clock['_requests']['calls']
                == arena['batches']+1 and 0 < clock['bytes'] and arena['read_s'] > 0, 'Partial frame timing')
        sampled += 1
        elapsed += arena['read_s']
        batches += arena['batches']
        data += clock['bytes']
        for name, row in clock.items():
            if name == 'bytes':
                continue
            require(set(row) == {'wall_ns', 'cpu_ns', 'calls'}
                    and all(type(v) is int and v >= 0 for v in row.values()), 'Invalid frame timer')
            part = parts.setdefault(name, dict(calls=0, wall_s=0., thread_cpu_s=0.))
            part['calls'] += row['calls']
            part['wall_s'] += row['wall_ns'] / 1e9
            part['thread_cpu_s'] += row['cpu_ns'] / 1e9
    if not sampled:
        return None
    residual = elapsed - sum(p['wall_s'] for name, p in parts.items() if name != 'drain_hashes')
    require(residual >= -1e-4, 'Receive components exceed the arena clock')
    return dict(updates=sampled, batches=batches, bytes=data, read_s=elapsed, other_read_s=residual,
                parts=parts, note='Header waits include Rust production and scheduling. Body reads include copies. '
                                  'Decode is _requests. Deferred hashes can overlap inference and are separate.')


def _blocks(clock, slot, decisions):
    """After duplex_clock.verify, close each block on the last lane1 save."""
    saves = {event['index']: event['clock'] for run in clock['runs']
             for event in run['events'] if event['event'] == 'saved'}
    require(saves.keys() == set(range(480)) and len(decisions) == 480
            and all(isfinite(saves[i]) and (not i or saves[i] > saves[i-1]) for i in range(480)),
            'Incomplete or unordered circuit saves')
    times = []
    for i in range(16, 240, 8):
        j = 2*i
        # A complete block includes all 16 updates and their saves.
        # Trim a pair at either edge to reduce cross-boundary overlap.
        t = saves[j-1]
        times.append(dict(start=i, large=large_pipe(slot, i),
                          unix_start=clock['unix_start']+(t-clock['start']),
                          seconds=saves[j+15]-t, decisions=sum(decisions[j:j+16]),
                          interior_s=saves[j+13]-saves[j+1], interior_decisions=sum(decisions[j+2:j+14])))
    return times


def _contrast(groups):
    """Pair adjacent AB or BA blocks per GPU. Pool matched positions by GPU seconds."""
    require(len(groups) in (1, 2) and all(len(v) == 28 for v in groups), 'Incomplete pipe crossover')
    all_rows = [row for rows in groups for row in rows]
    contrast = {}
    for mode, selected in (('standard', False), ('large', True)):
        subset = [r for r in all_rows if r['large'] is selected]
        require(len(subset) == 14*len(groups), 'Unbalanced transfer blocks')
        seconds, interior = (fsum(r[k] for r in subset) for k in ('seconds', 'interior_s'))
        games, inside = (len(subset)*n*432 for n in (16, 12))
        contrast[mode] = dict(seconds=seconds, games=games, games_h=games*3600/seconds,
                              voluntary_s=sum(r['decisions'] for r in subset)/seconds,
                              interior_s=interior, interior_games=inside, interior_games_h=inside*3600/interior,
                              interior_voluntary_s=sum(r['interior_decisions'] for r in subset)/interior)
    pairs = []
    for k in range(0, 28, 2):
        blocks = [rows[k:k+2] for rows in groups]
        require(all(a['large'] is not b['large'] for a, b in blocks), 'Unpaired transfer blocks')
        def ratio(key):
            control, treatment = (fsum(r[key] for pair in blocks for r in pair if r['large'] is flag)
                                  for flag in (False, True))
            return control/treatment  # Each arm has equal accepted games per pair.
        pairs.append(dict(start=blocks[0][0]['start'], games_h_ratio=ratio('seconds'),
                          interior_games_h_ratio=ratio('interior_s')))
    for k in ('games_h', 'interior_games_h', 'voluntary_s', 'interior_voluntary_s'):
        contrast[k+'_ratio'] = contrast['large'][k]/contrast['standard'][k]
    if len(groups) == 2:
        # The complementary schedules share progress indices, not a barrier.
        # Report actual simultaneous exposure rather than assuming alignment.
        overlap = 0.
        for a, b in zip(*groups, strict=True):
            require(a['start'] == b['start'] and a['large'] is not b['large'], 'Unmatched device blocks')
            overlap += max(0., min(r['unix_start']+r['seconds'] for r in (a, b))
                           - max(a['unix_start'], b['unix_start']))
        contrast['same_block_overlap_s'] = overlap
        contrast['same_block_gpu_time_fraction'] = 2*overlap/fsum(r['seconds'] for r in all_rows)
    return dict(contrast, adjacent_pairs=pairs, large_faster_pairs=sum(p['games_h_ratio'] > 1 for p in pairs))


def pipe(files, slot, count, clock=None, resumed=False):
    """Keep sampled reads by requested arm even when the OS refuses resizing."""
    require(type(count) is int and 1 <= count <= 480, 'Wrong circuit length')
    capacities, samples, decisions = defaultdict(Counter), defaultdict(dict), []
    reason = 'Restarted worker' if resumed else None
    for j in range(count):
        i, lane = j//2, f'lane{j%2}'
        key = f'{lane}/{i:04d}.ready.json'
        row = json.loads(files[key])
        upload, cap = row['upload'], row['pipe_capacity']
        large = large_pipe(slot, i)
        group = 'warmup' if i < 16 else 'large' if large else 'standard'
        require(upload['job'] == ('circuit-a', 'circuit-b')[slot] and upload['lane'] == lane
                and upload['iteration'] == i and upload['arena']['games'] == 432
                and set(cap) == {'before', 'after', 'request', 'error'}
                and all(type(v) is int and v >= 0 for v in cap.values())
                and cap['request'] == (1 << 20 if large else 0) and 0 < cap['before'] <= cap['after']
                and (large or not cap['error'] and cap['before'] == cap['after'])
                and (not cap['error'] or cap['before'] == cap['after']), 'Wrong pipe assignment or capacity')
        capacities[group][cap['before'], cap['after'], cap['error']] += 1
        if large and (cap['error'] or cap['after'] == cap['before'] or cap['after'] < cap['request']):
            reason = reason or 'Pipe increase refused or ineffective'
        if i % 8 == 0:
            samples[group][key] = files[key]
        decisions.append(row['log'][-4]['decisions'])
    by_request = {group: dict(
        capacities=[dict(before=b, after=a, error=e, updates=n) for (b, a, e), n in sorted(hist.items())],
        sampled=receive(samples[group])) for group, hist in capacities.items()}
    if clock is None:
        return dict(by_request=by_request)
    require(count == 480, 'Incomplete circuit crossover')
    if max(a for _, a, _ in capacities['standard']) >= min(a for _, a, _ in capacities['large']):
        reason = reason or 'Overlapping actual capacities'
    if reason:
        return dict(by_request=by_request, contrast=None, reason=reason)
    blocks = _blocks(clock, slot, decisions)
    return dict(by_request=by_request, blocks=blocks, contrast=_contrast([blocks]))


def pooled_pipe(devices):
    reports = [devices[k]['pipe'] for k in ('circuit-a', 'circuit-b')]
    if any(r['contrast'] is None for r in reports):
        return dict(contrast=None, reason='A device lacks an uninterrupted realized crossover')
    sampled = {}
    for mode in ('standard', 'large'):
        rows = [r['by_request'][mode]['sampled'] for r in reports]
        require(all(row['updates'] == 28 for row in rows), 'Missing sampled receive blocks')
        batches = sum(r['batches'] for r in rows)
        parts = {k: fsum(r['parts'].get(k, {}).get('wall_s', 0.) for r in rows)
                 for k in sorted(set().union(*(r['parts'] for r in rows)))}
        sampled[mode] = dict(updates=56, batches=batches, bytes=sum(r['bytes'] for r in rows),
                             read_s=fsum(r['read_s'] for r in rows), parts_s=parts,
                             body_us_per_batch=1e6*parts['body']/batches)
    return dict(contrast=_contrast([r['blocks'] for r in reports]), sampled=sampled,
                note='Ratios divide large by standard throughput. Adjacent pairs match training position. '
                     'First 16 iterations per lane excluded. Full blocks run between second-lane saves. '
                     'Interior excludes one pair at each boundary. Read timers sample the first iteration '
                     'per learner in each block. Deferred hashes may overlap inference.')


def published(attempt):
    import published_window
    jobs, course, scripts = circuit_results._inputs(attempt)
    output = {}
    for slot, job in enumerate(jobs):
        if (attempt/(job['name']+'.tar.gz')).is_file():
            files, window, sha = published_window.read(attempt, job)
            summary = circuit_results._review(files, window, job, course, scripts)
            output[job['name']] = dict(archive=sha, games=summary['games'], pace=summary['pace'],
                                       sampled=receive(files), pipe=pipe(files, slot, window['count']))
            del files
    return output


def report(attempt):
    frontier = attempt.parent.name == group_clock.FRONTIER
    spec = (curve_phases.curve_results.study_for(attempt.parent) if frontier else circuit_results.protocol())
    require(attempt.parent.name == spec.root, 'Expected E851 or E849')
    raw = (attempt/('frontier.verified.json' if frontier else 'circuit.verified.json')).read_bytes()
    trace = (attempt/'load.jsonl').read_bytes()
    deployment = json.loads((attempt/'deployed.json').read_bytes())
    header, ticks, end = monitor(trace, deployment, spec.launch, attempt.name)
    devices = {}
    for device, clock, files in _devices(attempt, json.loads(raw), spec):
        slot = device['slot']
        key = header['devices'][slot]
        anchor = clock['start']+(header['start_unix']-clock['unix_start'])
        polls = Polls(ticks, key, anchor, header['interval'])
        result = devices[device['job']] = dict(slot=slot, archive=device['archive'],
                                               monitor=polls.measure([(anchor, anchor+end)]))
        if not frontier:
            result['receive'] = receive(files)
            result['pipe'] = pipe(files, slot, 480, clock, device['resumed'])
        if device['resumed']:
            result.update(training=None, reason='Interrupted run has no common training clock')
        else:
            require(anchor <= clock['start'] < clock['end'] <= anchor+end, 'Training outside monitor')
            rows = list(curve_phases.measurements(clock, files))
            result.update(phases(clock, rows, polls, device['totals']))
            result['outside_training'] = polls.measure([(anchor, clock['start']), (clock['end'], anchor+end)])
        del files
    return dict(devices=devices, load_sha256=digest(trace), verified_sha256=digest(raw),
                pipe=None if frontier else pooled_pipe(devices),
                note='Busy fraction averages sampled GPU utilization. It cannot measure useful throughput. '
                     'Zero-utilization observations do not prove continuous idleness. Unbracketed seconds lack '
                     'adjacent successful polls under four seconds apart. Interior polls exclude one second '
                     'at either boundary. Only exclusive partitions training wall time. Tasks overlap. '
                     'Primary combines wide and tail rollout. Verify_credit includes audit and repair. '
                     'Stage and PPO use conservative bounds, with uncertain transitions kept separate. '
                     'Outside has no open learner iteration. Outside_training can include setup and backup. '
                     'Learner seconds sum both child timers and include concurrent work.')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--published', action='store_true', help='Read E851 receive samples during training')
    args = cli.parse_args()
    print(json.dumps((published if args.published else report)(args.attempt), allow_nan=False, indent=2))
