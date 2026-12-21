"""E876. Read-only CPU demand and two-lane timing sensitivity.

From game/ run python -IB bench/neural/actor_host_capacity.py ATTEMPT [ATTEMPT ...]
on completed E844, E849 or E851 studies. No simulator, models or cloud access.
"""
import argparse
from bisect import bisect_left, bisect_right
from dataclasses import replace
import json
from math import isfinite
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_activity as activity
import cloud_ceiling as gates
import curve_phases
from dual_report import digest, require
import group_clock


GOAL = 100_000


def demand(cpu_seconds, games, capacity):
    per_game = cpu_seconds/games
    needed = per_game * 2*GOAL/3600
    return dict(cpu_s_per_game=per_game, cores_at_goal=needed,
                quota_games_h_per_gpu=capacity*3600/(2*per_game),
                cut_cpu_per_game_pct=max(0., 100*(1-capacity/needed)))


def host(header, ticks, windows, games):
    """Bracket the entire joint interval. Only counters between polls are observed."""
    rows = [t for _, t in ticks]
    times = [t['t'] for t in rows]
    starts, ends = zip(*windows, strict=True)
    first = bisect_right(times, min(starts))-1
    last = bisect_left(times, max(ends))
    require(0 <= first < last < len(rows) and min(starts)-times[first] < 4
            and times[last]-max(ends) < 4, 'Missing endpoint poll')
    quota = rows[first]['container']['quota_cores']
    affinity = header['affinity_cores']
    require(isfinite(quota) and quota > 0 and type(affinity) is int and affinity > 0,
            'Expected finite cgroup capacity')
    capacity = min(quota, affinity)
    cumulative = ('usage_usec', 'nr_periods', 'nr_throttled', 'throttled_usec')
    for i in range(first, last+1):
        c = rows[i]['container']
        require(c['quota_cores'] == quota and all(type(c[k]) is int and c[k] >= 0 for k in cumulative)
                and (i == first or all(c[k] >= rows[i-1]['container'][k] for k in cumulative)),
                'Changed cgroup or regressed CPU counter')

    def interval(lo, hi):
        require(first <= lo < hi <= last, 'Invalid CPU interval')
        a, b = (rows[idx]['container'] for idx in (lo, hi))
        usage, periods, throttled, stalled = (b[k]-a[k] for k in cumulative)
        dt = times[hi]-times[lo]
        require(0 <= throttled <= periods > 0 and usage > 0, 'Invalid cgroup counters')
        return dict(polls=hi-lo+1, seconds=dt, cpu_s=usage/1e6, mean_cores=usage/1e6/dt,
                    throttled_period_fraction=throttled/periods, throttle_to_usage=stalled/usage)

    inside = interval(bisect_left(times, min(starts)), bisect_right(times, max(ends))-1)
    outside = interval(first, last)
    # Counter deltas in the largest interior interval and smallest containing
    # interval bound usage if monitor and training timestamps are aligned.
    bounds = [demand(d['cpu_s'], games, capacity) for d in (inside, outside)]
    samples = {}
    for label, lead, tail in [('both', 0, 0), ('steady', 120, 60)]:
        lo = bisect_left(times, max(starts)+lead)
        hi = bisect_right(times, min(ends)-tail)-1
        stats = interval(lo, hi)
        require(all(t['busy'] == [True, True] for t in rows[lo:hi+1]), 'Expected both workers')
        # Compare common-window CPU rates at the study's whole-clock
        # games/s. Counting just saves here would truncate boundary updates.
        samples[label] = stats | demand(stats['mean_cores']*fmean(b-a for a, b in windows), games, capacity)
    return dict(quota_cores=quota, affinity_cores=affinity, capacity_cores=capacity,
                inside=inside, outside=outside, sampling_bounds=bounds, **samples)


def timing(clock, files, games, *, phases=None):
    steps, shutdown = gates.extract(clock)
    measured = clock['end']-clock['start']
    replay = gates.elapsed(steps, shutdown)
    require(len(steps)*432 == games and abs(measured-replay) < 2, 'Failed to reconstruct training')
    # measurements() visits each lane separately. Gates alternate between the two.
    if phases is None:
        phases = list(curve_phases.measurements(clock, files))
    require(len(phases) == len(steps), 'Incomplete timing evidence')
    work = []
    for i, step in enumerate(steps):
        detail = phases[(i % 2)*(len(steps)//2)+i//2]
        update = json.loads(files[f'lane{i%2}/{i//2:04d}.ready.json'])
        arena = update['upload']['arena']
        run, infer = arena['seconds'], arena['inference_s']
        read = arena['read_s']+arena['pack_s']
        stage = detail['after_gate_low']
        require(run > 0 and min(read, infer) >= 0 and read+infer <= run
                and 0 <= stage <= step.learner and arena['games'] == 432, 'Invalid phase split')
        work.append((step, 1-infer/run, read/run, stage))

    def rate(host=1., stage=1., read=1.):
        adjusted = []
        for step, share, requests, staged in work:
            # Primary fractions apply equally before release and in the tail.
            ratio = 1-(1-host)*share-host*(1-read)*requests
            adjusted.append(replace(step, collector=ratio*step.collector, tail=ratio*step.tail,
                                    verify=host*step.verify, learner=step.learner-(1-host*stage)*staged))
        return games*3600/gates.elapsed(adjusted, shutdown)

    def minimum(stage):
        if rate(host=0, stage=stage) < GOAL:
            return None
        low, high = 0., 1.
        for _ in range(28):
            mid = (low+high)/2
            if rate(host=mid, stage=stage) >= GOAL:
                low = mid
            else:
                high = mid
        return 100*(1-low)

    return dict(games=games, measured_s=measured, replay_s=replay, measured_games_h=games*3600/measured,
                model_games_h=dict(baseline=rate(), free_learner=games*3600/gates.elapsed(steps, shutdown, learner=0.),
                                   stage_15=rate(stage=.15), stage_15_read_96_5=rate(stage=.15, read=.965),
                                   host_60_stage_15=rate(host=.6, stage=.15), host_50=rate(host=.5)),
                required_host_cut_pct=dict(ordinary=minimum(1.), stage_15=minimum(.15)))


def report(attempt):
    names = {group_clock.STREAM: 'stream', group_clock.FRONTIER: 'frontier', 'cloud-circuit-e851': 'circuit'}
    root = attempt.parent.name
    require(root in names, 'Expected E844, E849 or E851')
    name = names[root]
    spec = (activity.circuit_results.protocol() if name == 'circuit'
            else curve_phases.curve_results.study_for(attempt.parent))
    raw = (attempt/(name+'.verified.json')).read_bytes()
    trace = (attempt/'load.jsonl').read_bytes()
    deploy = json.loads((attempt/'deployed.json').read_bytes())
    header, ticks, end = activity.monitor(trace, deploy, spec.launch, attempt.name)
    verified = json.loads(raw)
    devices = (activity._devices(attempt, verified, spec) if name == 'circuit'
               else curve_phases.verified_devices(attempt, verified))
    reports, spans = {}, []
    for device, clock, files in devices:
        require(device['resumed'] is False and device['totals'], 'Need uninterrupted training')
        left = clock['unix_start']-header['start_unix']
        right = left+clock['end']-clock['start']
        require(0 <= left < right <= end, 'Training outside monitor')
        spans.append((left, right))
        reports[device['job']] = timing(clock, files, device['totals']['games'])
        del files
    require(len(reports) == len(spans) == 2, 'Missing worker')
    games = sum(d['games'] for d in reports.values())
    return dict(study=root, load_sha256=digest(trace), verified_sha256=digest(raw), devices=reports,
                cpu=host(header, ticks, spans, games), goal_per_gpu=GOAL,
                note='Cgroup CPU seconds include all container work. Cores are logical CPU equivalents. '
                     'Sampling bounds use the training union at inner/outer polls assuming aligned clocks. '
                     'Both and steady extrapolate only the simultaneous CPU rate over the mean GPU duration. '
                     'Steady trims 120s at start and 60s at end. Capacity assumes unchanged CPU/game. '
                     'Model suffixes are percent durations remaining. Host scales non-inference primary, '
                     'verification including credit and minimum after-gate staging. Read rescales read+pack '
                     'and stage rescales the remaining staging. Inference includes CPU work, and host times '
                     'include waits. Fixed contention and fixed PPO except the infeasible free learner bound. '
                     'These are sensitivities, not realized gains, CPU clock ratios or migration forecasts.')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempts', nargs='+', type=Path)
    for path in cli.parse_args().attempts:
        print(json.dumps(report(path.resolve(strict=True)), allow_nan=False), flush=True)
