"""E558. Read Linux scheduler counters during a running duplex training job.

No affinity changes, intervention or additional games. Pass the two exact
worker directories to the remote sampler. Save and summarize the returned
JSON on the operator. Times for different threads can overlap.
"""
import argparse
from collections import defaultdict
import json
import os
from pathlib import Path
import re
import time


def workers(dirs):
    if (len(set(dirs)) != 2 or len(dirs) != 2
            or not all(re.fullmatch('/tmp/trace7-[a-f0-9]{24}', d) for d in dirs)):
        raise ValueError('Expected two distinct pinned training directories')
    found = {}
    for proc in Path('/proc').glob('[0-9]*'):
        try:
            cwd = os.readlink(proc/'cwd')
            if cwd not in dirs:
                continue
            cmd = (proc/'cmdline').read_bytes().rstrip(b'\0').split(b'\0')
            if (len(cmd) < 4 or cmd[-1] not in (b'0', b'1')
                    or Path(os.fsdecode(cmd[-3])).name != 'queue_peer.py'
                    or not re.fullmatch(rb'/tmp/duplex-[a-zA-Z0-9_-]+', cmd[-2])):
                continue
            name = f'{dirs.index(cwd)}-{int(cmd[-1])}'
            trace = Path(os.fsdecode(cmd[-2]))/(cmd[-1].decode()+'.jsonl')
            if name in found:
                raise ValueError('Duplicate training process')
            found[name] = (proc, trace)
        except OSError:
            continue
    return found


def snapshot(proc, trace):
    threads = {}
    for task in (proc/'task').iterdir():
        try:
            role = 'main' if proc.name == task.name else 'autograd'
            if role != 'main' and not (task/'comm').read_text().startswith('pt_autograd'):
                continue
            cpu, delay, switches = map(int, (task/'schedstat').read_text().split())
            threads[task.name] = [role, cpu, delay, switches]
        except FileNotFoundError:
            continue
    try:
        rows = trace.read_bytes().split(b'\n')[:-1]
        gate = json.loads(rows[-1]) if rows else None
    except FileNotFoundError:
        gate = None
    return [time.monotonic_ns(), [gate['event'], gate['index']] if gate else None, threads]


def sample(dirs, seconds):
    if not 5 <= seconds <= 85:
        raise ValueError('Bounded training sample required')
    group = workers(dirs)
    if len(group) != 4:
        raise ValueError(f'Found {len(group)} of four learners')
    started = time.monotonic()
    rows = {}
    for i in range(seconds+1):
        time.sleep(max(0., started+i-time.monotonic()))
        for name, paths in group.items():
            rows.setdefault(name, []).append(snapshot(*paths))
    if group != workers(dirs):
        raise ValueError('Changed workers')
    return summarize(rows, seconds)


def summarize(rows, seconds):
    summary = {}
    for name, records in sorted(rows.items()):
        if len(records) != seconds+1:
            raise ValueError('Missing scheduler intervals')
        totals = defaultdict(lambda: [0]*5)
        for (start, gate, a), (end, last, b) in zip(records, records[1:]):
            if gate != last or not gate or gate[0] not in ('learning', 'rollout'):
                continue
            if end <= start or sum(v[0] == 'main' for k, v in a.items() if k in b) != 1:
                raise ValueError('Invalid clock or missing main thread')
            for tid in a.keys() & b.keys():
                role = a[tid][0]
                diffs = [y-x for x, y in zip(a[tid][1:], b[tid][1:], strict=True)]
                if len(diffs) != 3 or min(diffs) < 0 or b[tid][0] != role:
                    raise ValueError('Thread identity or counters changed')
                key = gate[0]+'_'+role
                row = totals[key]
                totals[key] = [x+y for x, y in zip(row, [1, end-start, *diffs], strict=True)]
        summary[name] = dict(totals)
    return dict(seconds=seconds, fields=['intervals', 'wall_ns', 'cpu_ns', 'runnable_ns', 'switches'], rows=summary)


def report(data):
    totals = defaultdict(lambda: [0]*5)
    if (set(data['rows']) != {'0-0', '0-1', '1-0', '1-1'}
            or data['fields'] != ['intervals', 'wall_ns', 'cpu_ns', 'runnable_ns', 'switches']
            or type(data['seconds']) is not int or not 5 <= data['seconds'] <= 85):
        raise ValueError('Invalid sample')
    for records in data['rows'].values():
        for key, row in records.items():
            if (not re.fullmatch('(learning|rollout)_(main|autograd)', key) or len(row) != 5
                    or not all(type(n) is int and n >= 0 for n in row) or min(row[:2]) == 0
                    or (key.endswith('_main') and row[0] > data['seconds'])):
                raise ValueError('Invalid scheduler record')
            totals[key] = [x+y for x, y in zip(totals[key], row, strict=True)]
    if not {'learning_main', 'rollout_main'}.issubset(totals):
        raise ValueError('No simultaneous training coverage')
    return {key: dict(intervals=n, wall_s=wall/1e9, cpu_pct=100*cpu/wall,
                      runnable_pct=100*wait/wall, switches_per_s=1e9*switches/wall)
            for key, (n, wall, cpu, wait, switches) in sorted(totals.items())}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--dirs', nargs=2)
    mode.add_argument('--report', type=Path)
    parser.add_argument('--seconds', type=int, default=75)
    args = parser.parse_args()
    print(json.dumps(sample(args.dirs, args.seconds) if args.dirs else report(json.loads(args.report.read_bytes())),
                     allow_nan=False))
