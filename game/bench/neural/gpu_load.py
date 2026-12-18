"""Sample two physical nvidia-smi devices together and the worker's shared Linux cgroup."""
import argparse
import csv
import json
import math
import os
from pathlib import Path
import subprocess
import time


FIELDS = ('index', 'uuid', 'name', 'utilization.gpu', 'utilization.memory', 'memory.used',
          'memory.total', 'power.draw', 'power.limit', 'temperature.gpu')
METRICS = ('util_pct', 'memory_util_pct', 'memory_mib', 'capacity_mib', 'power_w', 'limit_w', 'temp_c')


def _number(value):
    try:
        n = float(value)
        return n if math.isfinite(n) else None
    except ValueError:  # Unsupported readings, e.g. power on a virtual device.
        return None


def _devices(ids, timeout):
    # One query gives both devices the same sampling cadence. Never assume row order.
    cmd = ['nvidia-smi', '--query-gpu=' + ','.join(FIELDS), '--format=csv,noheader,nounits']
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, check=True)
    info, metrics = {}, {}
    for row in csv.reader(result.stdout.splitlines(), skipinitialspace=True):
        index, uuid, name, *values = map(str.strip, row)
        for key in ids:
            if key not in (index, uuid):
                continue
            if key in info or not uuid.startswith('GPU-'):
                raise ValueError('Ambiguous nvidia-smi device')
            info[key] = dict(index=index, uuid=uuid, name=name)
            data = dict(zip(METRICS, map(_number, values), strict=True))
            if data['util_pct'] is None or not 0 <= data['util_pct'] <= 100:
                raise ValueError('Missing GPU utilization')
            metrics[key] = data
    if len({r['uuid'] for r in info.values()}) != 2:
        raise ValueError('Expected two distinct visible nvidia-smi indices or full UUIDs')
    return info, metrics


def _read(path):
    try:
        return path.read_text().strip()
    except OSError:
        return ''


def _groups():
    # Resolve the process's controllers, including split cpu/cpuacct v1 mounts.
    # Never substitute the host-wide /proc/stat or memory counters.
    groups = {}
    for line in _read(Path('/proc/self/cgroup')).splitlines():
        _, controllers, member = line.split(':', 2)
        for c in controllers.split(','):
            groups[c] = Path(member)
    dirs = {}
    for line in _read(Path('/proc/self/mountinfo')).splitlines():
        mount, _, fs = line.partition(' - ')
        if not fs.startswith(('cgroup ', 'cgroup2 ')):
            continue
        root, target = map(Path, mount.split()[3:5])
        v2 = fs.startswith('cgroup2 ')
        for c in ('cpu', 'cpuacct', 'memory'):
            member = groups.get('' if v2 else c)
            if member is None or '..' in member.parts or not v2 and c not in fs.split()[2].split(','):
                continue
            # In a private cgroup namespace the membership is relative to its root.
            base = root if member.is_relative_to(root) else Path('/')
            directory = target / member.relative_to(base)
            if directory.is_dir():
                dirs[c] = directory
    return dirs


def _container(dirs):
    row = {}
    if 'cpu' in dirs:
        cpu = dirs['cpu']
        fields = dict(s.split() for s in _read(cpu / 'cpu.stat').splitlines() if len(s.split()) == 2)
        for k in ('usage_usec', 'nr_periods', 'nr_throttled', 'throttled_usec'):
            if k in fields:
                row[k] = int(fields[k])
        if 'throttled_time' in fields:
            row['throttled_usec'] = int(fields['throttled_time']) / 1000
        quota = _read(cpu / 'cpu.max').split() or [_read(cpu / f'cpu.cfs_{k}_us') for k in ('quota', 'period')]
        if len(quota) == 2 and all(v.isdigit() and int(v) > 0 for v in quota):
            row['quota_cores'] = int(quota[0]) / int(quota[1])
    if 'cpuacct' in dirs and 'usage_usec' not in row:
        usage = _read(dirs['cpuacct'] / 'cpuacct.usage')
        if usage.isdigit():
            row['usage_usec'] = int(usage) / 1000
    if 'memory' in dirs:
        mem = dirs['memory']
        for key, v2, v1 in [('memory_mib', 'current', 'usage_in_bytes'), ('memory_limit_mib', 'max', 'limit_in_bytes')]:
            value = _read(mem / ('memory.' + v2)) or _read(mem / ('memory.' + v1))
            if value.isdigit() and int(value) < 2**60:
                row[key] = int(value) / 2**20
    return row


def sample(path, *, devices='0,1', interval=2., max_seconds=43200., ready=None, stop=None, busy_flags=None):
    """Flush a JSON line per poll. The launcher owns the lifetime of the optional busy files."""
    ids = [s.strip() for s in devices.split(',')]
    if len(ids) != 2 or not all(ids) or len(set(ids)) != 2:
        raise ValueError('Specify two distinct nvidia-smi devices')
    if not all(math.isfinite(t) and t > 0 for t in (interval, max_seconds)):
        raise ValueError('Expected a positive finite interval and duration')
    files = [Path(p).resolve() for p in (path, ready, stop, *(busy_flags or ())) if p is not None]
    if len(files) != len(set(files)) or (busy_flags is not None and len(busy_flags) != 2):
        raise ValueError('Use distinct telemetry, ready, stop and busy paths')
    if ready and Path(ready).exists():
        raise FileExistsError(ready)

    def busy():
        return [Path(p).exists() for p in busy_flags] if busy_flags else None

    dirs = _groups()
    start = time.monotonic()
    deadline = start + max_seconds
    first = None
    with Path(path).open('x', encoding='utf8') as out:
        def emit(**data):
            print(json.dumps(dict(t=time.monotonic()-start, **data), allow_nan=False), file=out, flush=True)

        emit(start_unix=time.time(), interval=interval, max_seconds=max_seconds, devices=ids,
             gated=bool(busy_flags), affinity_cores=len(os.sched_getaffinity(0)) if hasattr(os, 'sched_getaffinity') else None)
        next_poll = start
        while time.monotonic() < deadline:
            if stop and Path(stop).exists():
                emit(end='stop')
                return
            delay = min(next_poll, deadline) - time.monotonic()
            if delay > 0:
                time.sleep(min(delay, .25))
                continue
            before = busy()
            try:
                info, readings = _devices(ids, max(.01, min(5., deadline-time.monotonic())))
            except (ValueError, OSError, subprocess.SubprocessError) as error:
                emit(error=str(error))
                if first is None:
                    raise
            else:
                if first and info != first:
                    emit(error='GPU assignment changed')
                    raise ValueError('GPU assignment changed')
                if not first:
                    emit(identity=info)
                after = busy()
                active = [a and b for a, b in zip(before, after)] if before else None
                emit(gpu=readings, container=_container(dirs), busy=active)
                if first is None and ready:
                    Path(ready).touch(exist_ok=False)
                first = info
            next_poll = max(next_poll + interval, time.monotonic())
        emit(end='deadline')


def _aggregate(samples, ids, interval, overlap):
    # Both devices share the same valid rows. Never bridge missing samples or an idle gap.
    def usable(r):
        return 'gpu' in r and (not overlap or all(r['busy']))

    rows = [r for r in samples if usable(r)]
    pairs = [(a, b) for a, b in zip(samples, samples[1:])
             if usable(a) and usable(b) and 0 < b['t'] - a['t'] <= 2 * interval]
    seconds = sum(b['t'] - a['t'] for a, b in pairs)

    def distribution(values):
        v = sorted(x for x in values if x is not None)
        return dict(n=len(v), mean=sum(v)/len(v), p95=v[math.ceil(.95 * len(v))-1], peak=v[-1]) if v else None

    gpu = {k: {name: distribution(r['gpu'][k][name] for r in rows) for name in METRICS} for k in ids}
    joint = {}
    for threshold in (80, 90):
        joint[f'both_ge{threshold}_fraction'] = (sum(all(r['gpu'][k]['util_pct'] >= threshold for k in ids)
                                                    for r in rows) / len(rows) if rows else None)
        for k in ids:
            gpu[k][f'ge{threshold}_fraction'] = (sum(r['gpu'][k]['util_pct'] >= threshold for r in rows)
                                                / len(rows) if rows else None)

    def delta(key):
        total = 0
        for a, b in pairs:
            old, new = a['container'].get(key), b['container'].get(key)
            if old is None or new is None or new < old:
                return None
            total += new - old
        return total if pairs else None

    usage, throttle = delta('usage_usec'), delta('throttled_usec')
    nr, periods = delta('nr_throttled'), delta('nr_periods')
    container = {k: distribution(r['container'].get(k) for r in rows)
                 for k in ('memory_mib', 'memory_limit_mib', 'quota_cores')}
    container.update(mean_cpu_cores=usage / (seconds * 1e6) if usage is not None else None,
                     throttled_s=throttle / 1e6 if throttle is not None else None,
                     throttled_period_fraction=nr / periods if periods and nr is not None else None)
    return dict(samples=len(rows), sampled_s=seconds, gpu=gpu, container=container, **joint)


def summary(path):
    """Paired sample statistics, including a separate simultaneous-job interval when gated."""
    with Path(path).open(encoding='utf8') as f:
        header = json.loads(next(f))
        rows = [json.loads(line) for line in f if line.endswith('\n')]
    ids = header['devices']
    samples = [r for r in rows if 'gpu' in r or 'error' in r]
    total = _aggregate(samples, ids, header['interval'], False)
    overlap = _aggregate(samples, ids, header['interval'], True) if header['gated'] else None
    return dict(devices=next((r['identity'] for r in rows if 'identity' in r), {}),
                samples=total['samples'], errors=sum('error' in r for r in samples),
                end=rows[-1].get('end') if rows else None, all=total, overlap=overlap,
                interval=header['interval'], start_unix=header['start_unix'], affinity_cores=header['affinity_cores'])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    collect = commands.add_parser('sample')
    collect.add_argument('path', type=Path)
    collect.add_argument('--devices', default='0,1', help='Two comma-separated nvidia-smi indices or full GPU UUIDs')
    collect.add_argument('--interval', type=float, default=2.)
    collect.add_argument('--max-seconds', type=float, default=43200.)
    collect.add_argument('--ready', type=Path)
    collect.add_argument('--stop', type=Path)
    collect.add_argument('--busy-flags', type=Path, nargs=2, metavar=('JOB0', 'JOB1'))
    commands.add_parser('summary').add_argument('path', type=Path)
    opts = vars(parser.parse_args())
    if opts.pop('command') == 'sample':
        sample(**opts)
    else:
        print(json.dumps(summary(**opts), indent=2, allow_nan=False))
