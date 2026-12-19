"""Check host CPU use against GPU activity during simultaneous collection and PPO.

From game/ run python -IB bench/neural/submit_contention.py ATTEMPT for
E521 or E513. Read local receipts, terminal archives and telemetry only.
"""
import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
from statistics import correlation, fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_phases
import curve_results
from dual_report import require
import heads_replicates as heads
import window_results


def windows(clock, files, start_unix):
    """After duplex clock verification, intersect all possible PPO timings."""
    offset = (clock['unix_start'] - start_unix) - clock['start']
    phases = iter(curve_phases.measurements(clock, files))
    updates = {}
    for run in clock['runs']:
        events = iter(run['events'])
        for i, (r, c, l, s) in enumerate(zip(events, events, events, events, strict=True)):
            index = l['index']
            require(index == 2*i+run['slot'] and index not in updates, 'Wrong duplex order')
            phase = next(phases)
            left = l['clock'] + phase['after_gate_high']
            right = l['clock'] + phase['after_gate_low'] + phase['ppo']
            require(l['clock'] <= left < right <= s['clock'], 'No certain PPO window')
            updates[index] = (left+offset, right+offset, r['clock']+offset, c['clock']+offset)
    # Only collector i+1 can overlap learner i. The final learner runs alone.
    result = []
    for i in range(len(updates)-1):
        left, right, _, _ = updates[i]
        _, _, start, end = updates[i+1]
        if max(left, start) < min(right, end):
            result.append((max(left, start), min(right, end), i, start, end))
    return result


def samples(ticks, ids, spans):
    """Count each host interval once. Both gates must hold on both GPUs throughout."""
    require(len(ids) == len(set(ids)) == len(spans) == 2 and len(ticks) >= 2, 'Expected two GPUs')
    quota = ticks[0]['container']['quota_cores']
    require(0 < quota < math.inf and all(
        set(t['gpu']) == set(ids) and all(0 <= g['util_pct'] <= 100 for g in t['gpu'].values())
        and t['container']['quota_cores'] == quota for t in ticks), 'Invalid device trace or quota')
    rows = []
    for prev, tick in zip(ticks, ticks[1:]):
        a, b = prev['t'], tick['t']
        usage, periods, throttled = (tick['container'][k]-prev['container'][k]
                                      for k in ('usage_usec', 'nr_periods', 'nr_throttled'))
        require(0 < b-a < 4 and 0 <= usage < math.inf and 0 <= throttled <= periods < math.inf,
                'Invalid poll interval or cgroup counters')
        active = [next(((i, start, end) for left, right, i, start, end in gpu
                        if left <= a and b <= right), None) for gpu in spans]
        if None in active:
            continue
        require(prev['busy'] == tick['busy'] == [True, True], 'Missing simultaneous work')
        rows.append(dict(cores=usage/1e6/(b-a), periods=periods, throttled=throttled,
                         gpu=[tick['gpu'][k]['util_pct'] for k in ids],
                         updates=tuple(i for i, _, _ in active),
                         age_2s=tuple(math.floor((b-start)/2) for _, start, _ in active),
                         decile=tuple(min(9, math.floor(10*(b-start)/(end-start))) for _, start, end in active)))
    return rows


def within(rows, key=None):
    """Pearson correlation after removing the two means within each joint stratum."""
    groups = defaultdict(list)
    for row in rows:
        groups[row[key] if key else None].append((row['cores'], fmean(row['gpu'])))
    xs, ys = [], []
    used = 0
    for pairs in groups.values():
        if len(pairs) < 2:
            continue
        used += 1
        x, y = zip(*pairs)
        mx, my = fmean(x), fmean(y)
        xs.extend(v-mx for v in x)
        ys.extend(v-my for v in y)
    r = correlation(xs, ys) if len(set(xs)) > 1 and len(set(ys)) > 1 else None
    return dict(intervals=len(xs), strata=used, r=r)


def means(rows):
    if not rows:
        return dict(intervals=0)
    return dict(intervals=len(rows), cores=fmean(r['cores'] for r in rows),
                activity_pct=[fmean(r['gpu'][i] for r in rows) for i in (0, 1)])


def summarize(rows):
    return dict(**means(rows), periods=sum(r['periods'] for r in rows),
                throttled_periods=sum(r['throttled'] for r in rows),
                raw=within(rows), within_updates=within(rows, 'updates'),
                within_age_2s=within(rows, 'age_2s'), within_decile=within(rows, 'decile'))


def report(attempt):
    import order_results
    import trace_results

    source = {'cloud-order-e521': order_results, 'cloud-trace-e513': trace_results}.get(attempt.parent.name)
    require(source is not None, 'Expected E521 or E513')
    spec, plan = source.protocol(), source.plan
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    with (attempt/'load.jsonl').open() as stream:
        header = json.loads(next(stream))
        trace = [json.loads(line) for line in stream]
    ids = header['devices']
    deployed = json.loads((attempt/'deployed.json').read_bytes())
    ticks = [t for t in trace if 'gpu' in t]
    require(deployed == dict(key=spec.launch, devices=ids, attempt=attempt.name)
            and header['interval'] == 2 and all('error' not in t for t in trace)
            and ticks and trace[-1].get('end') == 'stop', 'Mismatched or incomplete monitor')
    spans, archives = [], {}
    for slot, job in enumerate(jobs):
        name = job['name']

        def detail(files, panels):
            # Keep the trial-specific pass and training checks as well as
            # curve_results.device's receipts, coverage, clocks and panels.
            source.detail(files, panels, slot=slot)
            study = json.loads(files['study.json'])
            clock = study['clock']
            start = clock['unix_start']-header['start_unix']
            require(study['resumed'] is False and ticks[0]['t'] <= start
                    and ticks[-1]['t']+4 >= start + (clock['end']-clock['start']),
                    'Resumed or incomplete training trace')
            return windows(clock, files, header['start_unix'])

        device = curve_results.device(attempt, job, receipts[name], slot, pins, plan, spec,
                                      scripts=plan.SCRIPTS, coverage=source.coverage,
                                      window_check=window_results.terminal, matched=True, detail=detail)
        spans.append(device['detail'])
        archives[name] = device['archive']

    rows = samples(ticks, ids, spans)
    require(rows, 'No concurrent intervals')
    bands = [('lt14', 0, 14), ('14_22', 14, 22), ('22_28', 22, 28), ('ge28', 28, math.inf)]
    return dict(archives=archives, affinity_cores=header['affinity_cores'],
                quota_cores=ticks[0]['container']['quota_cores'], polls=len(ticks),
                all=summarize(rows), unthrottled=summarize([r for r in rows if not r['throttled']]),
                by_cores={k: means([r for r in rows if lo <= r['cores'] < hi]) for k, lo, hi in bands},
                note='Cgroup CPU cores over each poll interval versus mean GPU activity at its end. '
                'Both devices must be in certain PPO and collector gates throughout. Gates include '
                'verification and credit. Demean separately by paired update indices, paired collector '
                'ages or paired fractions of gate duration. Singletons excluded. Serial samples, '
                'unverified monitor values and changing batch sizes preclude causal or speed claims.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
