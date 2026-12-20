"""E818. Bound simultaneous evaluation with measured dual-device CPU demand.

Run from game/ with completed E770 and E786 attempts. A cgroup usage
counter already includes both devices. Use that counter exactly once.
A panel wave's interior excludes startup skew, its exterior includes
all activity while either evaluator is alive. Never total GPU busy
percentages. These are resource estimates, not wall time predictions.
"""
import argparse
import json
from math import isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_overlap import samples
import curve_phases
import curve_results
from dual_report import digest, require
import group_clock


def cpu(rows, start, end, quota):
    """Keep only whole intervals inside this phase to avoid double counting."""
    require(isfinite(quota) and 0 < quota and start < end, 'Invalid processor window')
    selected = [r for r in rows if start <= r['start'] and r['t'] <= end]
    require(selected and all(a['t'] == b['start'] for a, b in zip(selected, selected[1:]))
            and selected[0]['start']-start < 4 and end-selected[-1]['t'] < 4, 'Missing coverage')
    used = total = 0.
    slack = {limit: 0. for limit in (6, 12, quota)}
    for row in selected:
        duration = row['t']-row['start']
        require(0 < duration < 4 and 0 <= row['cpu_s'] < float('inf'), 'Broken cgroup sample')
        total += duration
        used += row['cpu_s']
        for limit in slack:
            slack[limit] += min(limit*duration, max(0., quota*duration-row['cpu_s']))
    return dict(sampled_s=total, cpu_s=used, cores=used/total, slack_s=slack,
                host_peak_mib=max(r['host_mib'] for r in selected))


def envelope(rows, left, right, quota):
    """Charge every whole bin that touched a panel, including unrelated CPU work."""
    bins = [r for r in rows if r['t'] > left and r['start'] < right]
    require(bins and bins[0]['start'] <= left < right <= bins[-1]['t'], 'Censored monitor')
    return cpu(bins, bins[0]['start'], bins[-1]['t'], quota)


def estimate(rows, spans, quota):
    """Separate the two cold parents, four midpoints and four endpoints."""
    require(len(spans) == 2 and all(len(s) == 5 and all(x < y for x, y in s)
            and all(a[1] <= b[0] for a, b in zip(s, s[1:])) for s in spans), 'Wrong wave order')
    windows = {}
    phases = ('before_midpoint', 'after_midpoint', 'parents', 'endpoints', 'midpoints')
    for name, pair in zip(phases, zip(*spans, strict=True), strict=True):
        start, end = max(p[0] for p in pair), min(p[1] for p in pair)
        windows[name] = cpu(rows, start, end, quota)
        windows[name]['overlap_s'] = end-start
        if name in ('parents', 'midpoints'):
            left, right = min(p[0] for p in pair), max(p[1] for p in pair)
            windows[name]['outer_cpu_s'] = envelope(rows, left, right, quota)['cpu_s']
    # The cold reference can keep running after midpoint weights exist. Any
    # spare earlier cores are unusable for a midpoint that has not frozen yet.
    early, late, parent, _, middle = windows.values()
    def uncovered(key):
        coverage = {}
        for limit, initial in early['slack_s'].items():
            carry = max(0., parent[key]-initial)
            available = late['slack_s'][limit]
            coverage[limit] = dict(cold_uncovered_s=carry, late_spare_s=available,
                                   both_uncovered_s=max(0., carry+middle[key]-available))
        return coverage

    return dict(waves=windows, uncovered_core_seconds=uncovered('cpu_s'),
                outer_uncovered_core_seconds=uncovered('outer_cpu_s'))


def report(folder):
    spec = curve_results.study_for(folder.parent)
    require(spec.root in group_clock.EARLY_ROOTS, 'Expected an early dual schedule')
    verified = json.loads((folder/(spec.root.split('-')[1]+'.verified.json')).read_bytes())
    raw = (folder/'load.jsonl').read_bytes()
    header, *trace = map(json.loads, raw.splitlines())
    ids = header['devices']
    ticks = [r for r in trace if 'gpu' in r]
    require(len(ids) == len(set(ids)) == 2 and header['interval'] == 2
            and trace[-1].get('end') == 'stop' and all('error' not in r for r in trace)
            and all(set(r['gpu']) == set(ids) for r in ticks)
            and json.loads((folder/'deployed.json').read_bytes())
            == dict(key=spec.launch, devices=ids, attempt=folder.name), 'Wrong worker monitor')
    spans, memory = [], []
    for device, clock, files in curve_phases.verified_devices(folder, verified):
        anchor = clock['start']+header['start_unix']-clock['unix_start']
        markers = [e for r in clock['runs'] for e in r['events'] if e['event'] == 'saved' and e['index'] == 31]
        require(len(markers) == 1 and device['slot'] == len(spans), 'Missing second midpoint save')
        midpoint = markers[0]['clock']
        study = json.loads(files['study.json'])
        groups = group_clock.intervals(study)
        require(len(groups) == 3 and [p['name'] for p in study['panels']]
                == ['direct', 'lane0-40', 'lane1-40', 'lane0-16', 'lane1-16'], 'Changed panel groups')
        # Inspect the midpoint demand before the endpoint pair in the
        # counterfactual timeline. Their real order in this archive is fixed.
        device_spans = [(clock['start'], midpoint), (midpoint, clock['end']), *groups]
        spans.append([(a-anchor, b-anchor) for a, b in device_spans])
        rows = list(samples(ticks, ids[device['slot']], 0.))
        memory.append([max(r['gpu_mib'] for r in rows if a <= r['t'] < b) for a, b in spans[-1]])
    quota = ticks[0]['container']['quota_cores']
    capacity = [ticks[0]['gpu'][k]['capacity_mib'] for k in ids]
    result = estimate(rows, spans, quota)
    return dict(host_limit_mib=ticks[0]['container']['memory_limit_mib'], root=spec.root, monitor=digest(raw), quota=quota, gpu_mib=capacity,
                peak_mib_train_early_late_parents_endpoints_midpoints=memory, **result)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path, nargs='+')
    for path in parser.parse_args().attempt:
        print(json.dumps(report(path.resolve(strict=True)), allow_nan=False))
