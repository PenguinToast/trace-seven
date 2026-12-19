"""E578. Verify the frozen stream benchmark and attribute the existing two-second GPU samples.

From game/ run python -IB bench/neural/streams_report.py ATTEMPT.
All inputs are local. No checkpoint loading and no paid service calls.
"""
import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import integrated_activity
from stream_fixture import ARCHIVE, require
import stream_results
import streams_plan as plan


def activity(header, ticks, devices):
    """Pair the outer UNIX clock with each child's monotonic timestamps on this host."""
    per_device = []
    for slot, records in devices.items():
        require(len(records) == 4 and slot in (0, 1), 'Incomplete outer timing')
        previous = previous_unix = 0.
        groups = defaultdict(list)
        uid = header['devices'][slot]
        for record in records:
            start, end, unix, stop = (record[k] for k in ('start', 'end', 'unix_start', 'unix_end'))
            require(type(record['slot']) is int and record['slot'] == slot
                    and all(type(x) in (int, float) and math.isfinite(x) for x in (start, end, unix, stop))
                    and previous <= start < end and previous_unix <= unix < stop
                    and abs((end-start)-(stop-unix)) < .5, 'Changed order, device or outer clock')
            previous, previous_unix = end, stop
            offset = unix-header['start_unix']-start
            raw = record['trial']
            actor, learner = raw['actor'], raw['learner']
            require(start <= learner['input']['start'] and ticks[0]['t'] <= start+offset
                    and end+offset <= ticks[-1]['t']+4, 'Missing deployment coverage')
            for a, b, t in zip(actor['trials'], learner['trials'], raw['summary']['trials'], strict=True):
                left, right = min(a['start'], b['start']), max(a['end'], b['end'])
                require(start <= left < right <= end, 'Trial outside process lifetime')
                # Exclude one second near stage changes because device counters integrate over time.
                samples = [row['gpu'][uid] for row in ticks if left+offset+1 <= row['t'] < right+offset-1]
                require(samples and all(0 < g['power_w'] < math.inf for g in samples), 'Missing interior samples')
                groups[raw['mode'], t['mode']].extend(samples)
        require(set(groups) == {(m,k) for m in ('split','shared') for k in ('serial','overlap')},
                'Incomplete phase coverage')
        per_device.append(dict(slot=slot, start=records[0]['unix_start'], end=previous_unix,
                               groups=[dict(mode=m, schedule=k, samples=len(rows),
                                            activity_pct=fmean(g['util_pct'] for g in rows),
                                            watts=fmean(g['power_w'] for g in rows))
                                       for (m,k), rows in sorted(groups.items())]))
    require({d['slot'] for d in per_device} == {0, 1}, 'Need both GPUs')
    overlap = min(d['end'] for d in per_device)-max(d['start'] for d in per_device)
    require(overlap > 0, 'Missing concurrent campaigns')
    return dict(devices=per_device, concurrent_span_s=overlap,
                note='Campaign overlap includes warmup and setup. Device samples use measured interior '
                'windows only. Activity is distinct from achieved compute throughput.')


def report(attempt):
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Wrong experiment')
    pins = plan.build(check=True)
    names = [j['name'] for j in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    records = {i: index.records(attempt, name, receipts[name]) for i, name in enumerate(names)}
    trials = {slot: [entry['trial'] for entry in rows] for slot, rows in records.items()}
    result = stream_results.report(ARCHIVE, trials)
    header, ticks = integrated_activity.read_trace(attempt, pins['launch'])
    return dict(pins=pins, archives=receipts, activity=activity(header, ticks, records), **result)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    print(json.dumps(report(p.parse_args().attempt), allow_nan=False))
