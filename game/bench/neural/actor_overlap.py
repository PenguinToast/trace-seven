"""E812. Attribute E786's archived GPU polls and CPU counters to training phases.

From game/ run python -IB bench/neural/actor_overlap.py ATTEMPT. Read the local
balance.verified.json, terminal receipts, ordered action tapes and load.jsonl.
No models, simulator, device queries or network calls are needed.
"""
import argparse
from collections import defaultdict
import heapq
import json
import math
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_phases
import curve_results
from dual_report import digest, require
import group_clock
from native_dispatch import dispatch
import ppo_capacity


def partition(clock, measurements):
    """Partition two verified lanes once. Isolate uncertainty at both PPO boundaries."""
    rows = iter(measurements)
    cuts = {clock['start'], clock['end']}
    spans = []
    for run in clock['runs']:
        events = iter(run['events'])
        for r, c, l, s in zip(events, events, events, events, strict=True):
            m = next(rows)
            w = c['early']
            low, high = (l['clock'] + m[k] for k in ('after_gate_low', 'after_gate_high'))
            stamps = (r['clock'], c['clock'], max(c['clock'], w['primary_end']), w['verified'],
                      l['clock'], low, high, low+m['ppo'], high+m['ppo'], s['clock'])
            names = ('wide', 'tail', 'verify_credit', 'admission', 'stage', 'uncertain',
                     'ppo', 'uncertain', 'finish')
            require(clock['start'] <= stamps[0] and list(stamps) == sorted(stamps)
                    and stamps[-1] <= clock['end'], 'Inconsistent phase bounds')
            spans.extend(zip(stamps[:-1], stamps[1:], names, strict=True))
            cuts.update(stamps)
    require(next(rows, None) is None, 'Unexpected phase measurements')
    boundaries = sorted(cuts)
    result = []
    for a, b in zip(boundaries, boundaries[1:]):
        phases = sorted(k for lo, hi, k in spans if lo <= a < hi)
        require(len(phases) <= 2 and phases.count('wide') <= 1, 'Invalid wide collector overlap')
        result.append((a, b, '+'.join(phases) or 'outside'))
    return result


def completed(lengths, slots, limit):
    """Count only rows from *finished* games when live width first drops to limit."""
    require(0 < limit < slots <= len(lengths), 'Invalid handoff width')
    batches = dispatch(lengths, slots)
    start = next((i for i, width in enumerate(batches) if width <= limit), len(batches))
    # New games start on the previous occupant's final tick. Multiple
    # vacancies on the same tick receive the next jobs in wire order.
    ends = lengths[:slots]
    heapq.heapify(ends)
    finished = sum(n for n in lengths[:slots] if n <= start)
    for n in lengths[slots:]:
        end = ends[0]+n
        heapq.heapreplace(ends, end)
        if end <= start:
            finished += n
    return dict(released_at=batches[start] if start < len(batches) else 0,
                tail_frames=len(batches)-start, tail_rows=sum(batches[start:]),
                finished_row_share=finished/sum(lengths))


def actor(clock, files):
    """Check all primary logs, including any provisional tape preceding a repair."""
    markers, shares = [], defaultdict(list)
    for i in range(80):
        slot, update = i%2, i//2
        stem = f'lane{slot}/{update:04d}'
        markers.append(json.loads(files[stem+'.ready.json']))
        tape = next(files[stem+suffix] for suffix in
                    ('.provisional.json', '.disputed.json', '.choices.json') if stem+suffix in files)
        lengths = [len(t) for t in json.loads(tape)]
        early = clock['runs'][slot]['events'][4*update+1]['early']
        for width in (128, 64, 32):
            result = completed(lengths, 384, width)
            shares[width].append(result.pop('finished_row_share'))
            if width == 32:
                require(all(early[k] == v for k, v in result.items()), 'Tape differs from handoff')
    return dict(**ppo_capacity.primary_costs(files, markers),
                mean_finished_row_share={k: fmean(v) for k, v in shares.items()})


def samples(ticks, device, anchor):
    """Attach the preceding cgroup interval to each point sample in coordinator time."""
    first = ticks[0]['container']
    quota, limit = first['quota_cores'], first['memory_limit_mib']
    capacity = ticks[0]['gpu'][device]['capacity_mib']
    require(all(0 < v < math.inf for v in (quota, limit, capacity)), 'Invalid capacity')
    for prev, tick in zip(ticks, ticks[1:]):
        c, gpu = tick['container'], tick['gpu'][device]
        usage, throttle = (c[k]-prev['container'][k] for k in ('usage_usec', 'throttled_usec'))
        require(0 < tick['t']-prev['t'] < 4 and 0 <= usage < math.inf and 0 <= throttle < math.inf
                and c['quota_cores'] == quota and c['memory_limit_mib'] == limit
                and gpu['capacity_mib'] == capacity and 0 <= gpu['util_pct'] <= 100
                and 0 <= gpu['memory_mib'] <= capacity and 0 <= c['memory_mib'] <= limit,
                'Incomplete monitor, changed limits or invalid counter')
        yield dict(start=anchor+prev['t'], t=anchor+tick['t'], cpu_s=usage/1e6, throttle_s=throttle/1e6,
                   gpu_pct=gpu['util_pct'], gpu_mib=gpu['memory_mib'], host_mib=c['memory_mib'])


def measure(spans, polls):
    """GPU samples are point estimates. Never split a CPU delta across phases."""
    seconds, gpu, interior, cpu = 0., [], [], []
    for left, right in spans:
        seconds += right-left
        for row in polls:
            if left <= row['t'] < right:
                gpu.append(row['gpu_pct'])
                if min(row['t']-left, right-row['t']) >= 1:
                    interior.append(row['gpu_pct'])
            if left <= row['start'] and row['t'] <= right:
                cpu.append(row)
    dt = sum(row['t']-row['start'] for row in cpu)
    return dict(seconds=seconds, samples=len(gpu), active_pct=fmean(gpu) if gpu else None,
                interior_samples=len(interior), interior_pct=fmean(interior) if interior else None,
                cpu_intervals=len(cpu), cpu_sampled_s=dt,
                cpu_cores=sum(r['cpu_s'] for r in cpu)/dt if dt else None,
                throttle_s_per_s=sum(r['throttle_s'] for r in cpu)/dt if dt else None)


def report(attempt):
    require(attempt.parent.name == group_clock.BALANCE, 'Expected E786')
    verified = json.loads((attempt/'balance.verified.json').read_bytes())
    raw = (attempt/'load.jsonl').read_bytes()
    header, *trace = map(json.loads, raw.splitlines())
    ids = header['devices']
    deployment = json.loads((attempt/'deployed.json').read_bytes())
    ticks = [t for t in trace if 'gpu' in t]
    require(deployment == dict(key=curve_results.study_for(attempt.parent).launch,
                               devices=ids, attempt=attempt.name)
            and len(ids) == len(set(ids)) == 2 and trace[-1].get('end') == 'stop'
            and header['interval'] == 2 and not any('error' in t for t in trace)
            and len(ticks) >= 2 and all(set(t['gpu']) == set(ids) for t in ticks),
            'Mismatched or incomplete monitor')
    devices = {}
    for device, clock, files in curve_phases.verified_devices(attempt, verified):
        key = ids[device['slot']]
        anchor = clock['start']+(header['start_unix']-clock['unix_start'])
        polls = list(samples(ticks, key, anchor))
        start, end = clock['start'], clock['end']
        require(polls[0]['t'] <= start < end <= polls[-1]['t'], 'Missing training coverage')
        active = [r for r in polls if start <= r['t'] < end]
        groups = defaultdict(list)
        for a, b, phase in partition(clock, curve_phases.measurements(clock, files)):
            groups[phase].append((a, b))
        phases = {k: measure(v, polls) for k, v in sorted(groups.items())}
        total = measure([(start, end)], polls)
        overlap = sum(r['seconds'] for k, r in phases.items()
                      if 'tail' in k.split('+') and 'wide' in k.split('+'))
        totals = device['totals']
        require(math.isclose(sum(p['seconds'] for p in phases.values()), totals['seconds'])
                and sum(p['samples'] for p in phases.values()) == len(active)
                and math.isclose(overlap, totals['handoff']['tail_overlap_s']),
                'Changed training window or tail overlap')
        devices[device['job']] = dict(archive=device['archive'], games=totals['games'],
            games_h=totals['games_h'], voluntary_s=totals['voluntary_s'], training=total, phases=phases,
            primary_overlap_s=overlap, primary=actor(clock, files),
            peak_gpu_mib=max(r['gpu_mib'] for r in active), capacity_mib=ticks[0]['gpu'][key]['capacity_mib'],
            peak_host_mib=max(r['host_mib'] for r in active))
        del files
    return dict(devices=devices, load_sha256=digest(raw), affinity_cores=header['affinity_cores'],
                quota_cores=ticks[0]['container']['quota_cores'],
                memory_limit_mib=ticks[0]['container']['memory_limit_mib'],
                note='Training only. Wide ends at handoff, tail at primary completion. Verify_credit '
                     'includes repair and audit. Stage and PPO are conservative windows, uncertain '
                     'covers both inferred transitions. Finish includes save and gate release. '
                     'Active is sampled GPU busy time, not FLOPs. Interior polls are at least 1 s '
                     'from either boundary. CPU and host memory cover the shared container. CPU '
                     'deltas must fit entirely inside each interval. Do not add host usage across GPUs. '
                     'Finished shares use primary tapes before repair, averaged across updates.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
