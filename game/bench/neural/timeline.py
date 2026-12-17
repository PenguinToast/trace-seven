"""Summarize one native_queue.py --timeline trace as JSON, without PyTorch.

Only CPU ProfilerStep windows count. Kineto already excludes wait/warmup.
Times are in microseconds. Busy is the union across streams on one device.
Idle means no traced kernel, copy or memset, including the edges of each
step. It does not imply the device was free of other processes or explain
why the queue stalled. CPU phase attribution reports coincidence with a
named host interval only. Profiling can perturb these intervals.

Kernel categories are name heuristics ranked by summed kernel duration,
which can exceed busy time when streams overlap. Transfer bytes count a
copy once, and only if its entire duration was observed and bytes reported.
Directional rates are decimal payload GB/s during the union of that
direction's copy intervals. They do not measure kernel memory bandwidth.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re


PHASES = {'queue.receive', 'queue.pack', 'queue.hash', 'queue.submit', 'queue.wait', 'queue.send'}


def _family(name):
    name = name.lower()
    for family, terms in (
        ('attention', ('attention', 'flash_fwd', 'fmha')),
        ('matrix', ('gemm', 'gemv', 'matmul', 'sgemm', 'cutlass')),
        ('softmax', ('softmax',)),
        ('normalization', ('norm',)),
        ('recurrent', ('gru', 'lstm', 'rnn')),
        ('indexing', ('index', 'gather', 'scatter', 'embedding')),
        ('reduction', ('reduce', 'reduction', 'scan')),
        ('elementwise', ('elementwise', 'pointwise', 'unrolled_element')),
        ('layout', ('transpose', 'catarray', 'copy_kernel', 'concat')),
    ):
        if any(term in name for term in terms):
            return family
    return 'other'


def _merge(intervals):
    merged = []
    for a, b in sorted(intervals):
        if merged and a <= merged[-1][1]:
            merged[-1] = (merged[-1][0], max(b, merged[-1][1]))
        else:
            merged.append((a, b))
    return merged


def _duration(intervals):
    return sum(b - a for a, b in intervals)


def _window(step, start, end, spans, gaps, phases):
    host = sorted((max(start, a), min(end, b), name)
                  for a, b, name in phases if a < end and b > start)
    if any(x[1] > y[0] for x, y in zip(host, host[1:])):
        raise ValueError('Overlapping queue phases cannot be attributed exclusively')
    idle = Counter({name: 0 for _, _, name in host})
    kernels, copies, sets = (spans[k] for k in ('kernel', 'gpu_memcpy', 'gpu_memset'))
    busy = _merge(kernels + copies + sets)
    compute = _duration(_merge(kernels))
    copy = _duration(_merge(copies))
    overlap = compute + copy - _duration(_merge(kernels + copies))
    cursor = start
    for a, b in busy + [(end, end)]:
        if cursor < a:
            gaps.append((a - cursor, step, cursor - start))
            for left, right, phase in host:
                idle[phase] += max(0, min(right, a) - max(left, cursor))
        cursor = b
    idle_ns = end - start - _duration(busy)
    idle['unattributed'] = idle_ns - sum(idle.values())
    # An entirely quiet step has one gap, counted once as leading idle.
    return dict(duration=end-start, kernel_busy=compute, copy=copy, kernel_copy_overlap=overlap,
                memset=_duration(_merge(sets)), gpu_busy=_duration(busy), idle=idle_ns,
                leading_idle=busy[0][0]-start if busy else end-start,
                trailing_idle=end-busy[-1][1] if busy else 0), idle


def _metrics(ns, idle):
    return {**{k + '_us': v / 1000 for k, v in ns.items()},
            'idle_by_phase_us': {k: v / 1000 for k, v in idle.items()},
            **{k + '_pct': 100 * ns[k] / ns['duration'] for k in ('kernel_busy', 'gpu_busy', 'idle')}}


def summarize(trace, *, skip=0, top=8):
    if skip < 0 or top < 1:
        raise ValueError('Use nonnegative skip and positive top')
    events = trace['traceEvents'] if isinstance(trace, dict) else trace
    steps, device, phases = [], [], []
    for e in events:
        if e.get('ph') != 'X' or not e.get('dur'):
            continue
        cat = e.get('cat')
        step = re.fullmatch(r'ProfilerStep#([0-9]+)', e.get('name', ''))
        if step and cat in ('user_annotation', 'cpu_op', None):
            target, tag = steps, int(step[1])
        elif cat in ('user_annotation', 'cpu_op') and e.get('name') in PHASES:
            target, tag = phases, e['name']
        elif cat in ('kernel', 'gpu_memcpy', 'gpu_memset'):
            target, tag = device, e
        else:
            continue  # Excludes CPU CUDA runtime calls and device annotations.
        start, duration = round(e['ts'] * 1000), round(e['dur'] * 1000)
        if duration > 0:
            target.append((start, start + duration, tag))
    windows = sorted(steps)[skip:]
    if not windows:
        return dict(status='no_steps', reason='No active CPU ProfilerStep windows selected')
    if any(x[1] > y[0] for x, y in zip(windows, windows[1:])):
        raise ValueError('Overlapping CPU profiler steps')
    report = dict(step_count=len(windows), skipped=skip, step_ids=[i for _, _, i in windows])
    intervals = [dict(kernel=[], gpu_memcpy=[], gpu_memset=[]) for _ in windows]
    categories, copies, known = Counter(), Counter(), Counter()
    incomplete, devices = Counter(), set()
    transfers = defaultdict(list)
    for start, end, e in device:
        covered = 0
        for (a, b, _), spans in zip(windows, intervals):
            left, right = max(start, a), min(end, b)
            if left < right:
                spans[e['cat']].append((left, right))
                covered += right - left
        if not covered:
            continue
        args = e.get('args', {})
        devices.add(args.get('device', e.get('pid')))
        if e['cat'] == 'kernel':
            categories[_family(e['name'])] += covered
        if e['cat'] == 'gpu_memcpy':
            matches = re.findall(r'\b([HDP])to([HDP])\b', e.get('name', ''), re.I)
            direction = 'to'.join(s.upper() for s in matches[0]) if len(matches) == 1 else 'other'
            transfers[direction].extend((max(start, a), min(end, b))
                                        for a, b, _ in windows if a < end and b > start)
            copies[direction] += 1
            size = args.get('bytes')
            if covered == end-start and str(size).isdecimal():
                known[direction] += int(size)
            else:
                incomplete[direction] += 1
    if not devices:
        return dict(report, status='no_cuda_events', reason='No usable CUDA events in the selected steps')
    if len(devices) != 1:
        raise ValueError('Expected one GPU')
    report.update(copies=dict(copies), known_bytes=dict(known), unknown_or_partial_copies=sum(incomplete.values()),
                  transfer_bytes=None if incomplete else sum(known.values()))
    if not categories:
        return dict(report, status='no_cuda_kernels', reason='Only memory operations observed, no CUDA kernels')
    active = {key: _duration(_merge(spans)) for key, spans in transfers.items()}
    # Bytes / ns gives decimal GB/s. Never divide a partial byte count
    # by the duration of all observed transfers.
    report.update(copy_active_us={k: ns / 1000 for k, ns in active.items()},
                  copy_payload_GB_s={k: None if incomplete[k] or k == 'other' else known[k] / ns
                                     for k, ns in active.items()})
    totals, by_phase, per_step, gaps = Counter(), Counter(), [], []
    for (start, end, step), spans in zip(windows, intervals):
        values, idle = _window(step, start, end, spans, gaps, phases)
        totals.update(values)
        by_phase.update(idle)
        per_step.append(dict(step=step, **_metrics(values, idle)))
    work = sum(categories.values())
    return dict(report, status='ok', **_metrics(totals, by_phase), steps=per_step, idle_gaps=len(gaps),
                largest_gaps=[dict(step=i, offset_us=t/1000, duration_us=d/1000)
                              for d, i, t in sorted(gaps, reverse=True)[:top]],
                kernel_work_us=work/1000,
                kernel_categories=[dict(category=k, work_us=v/1000, pct=100*v/work)
                                   for k, v in categories.most_common(top)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('trace', type=Path)
    parser.add_argument('--skip', type=int, default=0, help='Drop this many leading active steps')
    parser.add_argument('--top', type=int, default=8, help='Number of gaps and kernel categories to show')
    args = parser.parse_args()
    with args.trace.open(encoding='utf-8-sig') as source:
        print(json.dumps(summarize(json.load(source), skip=args.skip, top=args.top), allow_nan=False))
