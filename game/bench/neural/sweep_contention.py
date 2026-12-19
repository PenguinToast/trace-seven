"""Pair the two PPO sweeps within each verified duplex update.

From game/ run python -IB bench/neural/sweep_contention.py ATTEMPT VERIFIED_JSON.
Use the local, uninterrupted E494, E513, E521, E541 or E542 curve report.
No checkpoints, training processes or cloud connections are opened.
"""
import argparse
import json
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_contention
import curve_phases
import curve_results
from dual_report import require
import integrated_activity


def bounds(row):
    p = row['phases']
    return tuple(row['learning'] + p['after_gate_'+key] for key in ('low', 'high'))


def native_end(row):
    """The native timer starts with rollout and stops after writing choices.

    Early credit is subtracted from rollout and added to credit. Taking
    their sum keeps its overlap with verification out of this subtraction.
    Restore the actor gate wait to the recorded native duration.
    """
    p = row['phases']
    tail = (p['rollout_raw'] - p['native_ex_wait'] - p['rollout_wait']
            + p['credit'] + p['staging_raw'])
    start, collected = row['collector']
    lo, hi = bounds(row)
    require(start <= hi-tail and lo-tail <= collected, 'Impossible native window')
    return max(start, lo-tail), min(collected, hi-tail)


def pair(row, actor, samples):
    """Count only samples at least one second inside every possible placement."""
    lo, hi = bounds(row)
    if actor is not None:
        start = actor['collector'][0]
        early, late = native_end(actor)
    result = []
    for key, allocation in zip(('sweep1', 'sweep2'), row['passes'], strict=True):
        seconds = row['phases'][key]
        left, right = hi, lo+seconds
        low = high = 0.
        if actor is not None:
            # Shifting a fixed-length pass across the shortest possible
            # native window minimizes overlap at one of the two endpoints.
            low = min(seconds, max(0., min(early, lo+seconds)-max(start, lo)),
                      max(0., min(early, hi+seconds)-max(start, hi)))
            high = min(seconds, max(0., min(hi+seconds, late)-max(lo, start)))
        interior = [gpu for stamp, gpu in samples if left+1 <= stamp < right-1]
        result.append(dict(seconds=seconds, board=allocation['board'], actions=allocation['actions'],
                           minimum_native_s=low, maximum_native_s=high, samples=interior))
        lo += seconds
        hi += seconds
    return tuple(result)


def compare(pairs):
    """Keep the timing population intact. Pair the device readings by update."""
    observed = [(a, b) for a, b in pairs if a['samples'] and b['samples']]
    result = []
    for i in range(2):
        rows = [p[i] for p in pairs]
        seconds = sum(r['seconds'] for r in rows)
        info = dict(mean_s=seconds/len(rows),
                    board=sum(r['board'] for r in rows), actions=sum(r['actions'] for r in rows),
                    minimum_native_fraction=sum(r['minimum_native_s'] for r in rows)/seconds,
                    maximum_native_fraction=sum(r['maximum_native_s'] for r in rows)/seconds,
                    samples=sum(len(p[i]['samples']) for p in observed))
        if observed:
            for metric in ('util_pct', 'power_w'):
                info[metric] = fmean(fmean(s[metric] for s in p[i]['samples']) for p in observed)
        result.append(info)
    first, second = result
    time_ratio = second['mean_s']/first['mean_s']
    allocation_ratio = (second['board']+second['actions'])/(first['board']+first['actions'])
    return dict(updates=len(pairs), observed=len(observed), first=first, second=second,
                second_slower=sum(a['seconds'] < b['seconds'] for a, b in pairs),
                time_ratio=time_ratio, slot_ratio=allocation_ratio,
                time_per_slot_ratio=time_ratio/allocation_ratio)


def split(clock, files, samples):
    rows, _ = curve_contention.updates(clock, files)
    require(len(rows) >= 4, 'Missing steady updates')
    pairs = [pair(row, actor, samples)
             for row, actor in zip(rows, rows[1:]+[None], strict=True)]
    # The first update of each child can pay setup. The final learner
    # has no concurrent collector, so use it only as a small diagnostic.
    return dict(initial=pairs[:2], steady=pairs[2:-1], drained=pairs[-1:])


def report(attempt, verified):
    spec = curve_results.study_for(attempt.parent)
    header, ticks = integrated_activity.read_trace(attempt, spec.launch)
    devices, pooled = {}, {}
    for device, clock, files in curve_phases.verified_devices(attempt, verified):
        gpu = header['devices'][device['slot']]
        anchor = clock['start'] + (header['start_unix']-clock['unix_start'])
        samples = [(anchor+t['t'], t['gpu'][gpu]) for t in ticks]
        require(samples[0][0] <= clock['start'] and samples[-1][0]+4 >= clock['end']
                and all(0 <= g['power_w'] < float('inf') for _, g in samples),
                'Missing device coverage or invalid power')
        groups = split(clock, files, samples)
        del files
        devices[device['job']] = dict(archive=device['archive'],
                                      **{k: compare(v) for k, v in groups.items()})
        for k, rows in groups.items():
            pooled.setdefault(k, []).extend(rows)
    return dict(devices=devices, pooled={k: compare(v) for k, v in pooled.items()},
                note='Second divided by first. Compare passes of the same verified update. '
                     'Activity and watts are whole-device means over matched updates. '
                     'Native includes host work, simulation and choice logging. '
                     'These clocks do not identify CUDA kernel durations.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('verified', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, json.loads(args.verified.read_bytes())), indent=2, allow_nan=False))
