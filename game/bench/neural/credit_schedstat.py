"""E1013. Sample scheduled and runnable CPU time without intervening in training.

Send this source and the two authenticated job directories to python -IB
on the E991 host. No output files there. Sample main threads of the learner
and its 12 Bun verifiers, and all stable primary actor threads. Omit phase
transitions, exited threads and collector waits from steady-state estimates.
"""
import json
import os
from pathlib import Path
import re
import sys
import time


def identity(task):
    stat = (task/'stat').read_text().rsplit(')', 1)[1].split()
    return int(task.name), int(stat[19]), int(stat[1])


def learners(dirs):
    if len(set(dirs)) != 2 or not all(re.fullmatch('/tmp/trace7-[a-f0-9]{24}', d) for d in dirs):
        raise ValueError('Expected two E991 directories')
    found = {}
    for proc in Path('/proc').glob('[0-9]*'):
        try:
            cwd = os.readlink(proc/'cwd')
            if cwd not in dirs:
                continue
            cmd = (proc/'cmdline').read_bytes().rstrip(b'\0').split(b'\0')
            if (len(cmd) < 4 or cmd[-1] not in (b'0', b'1')
                    or Path(os.fsdecode(cmd[-3])).name != 'queue_credit_stage.py'
                    or not re.fullmatch(rb'/tmp/duplex-[a-zA-Z0-9_-]+', cmd[-2])):
                continue
            lane = 2*dirs.index(cwd)+int(cmd[-1])
            trace = Path(os.fsdecode(cmd[-2]))/(cmd[-1].decode()+'.jsonl')
            if lane in found or not trace.is_file() or trace.resolve() != trace:
                raise ValueError('Unexpected learner or timeline')
            found[lane] = proc, trace, identity(proc), cwd
        except FileNotFoundError:
            continue
    if set(found) != set(range(4)):
        raise ValueError('Expected four active E991 learners')
    return [found[k] for k in range(4)]


def phase(path):
    with path.open('rb') as f:
        f.seek(max(0, f.seek(0, 2)-4096))
        gate = json.loads(f.read().split(b'\n')[-2])
    return gate['index'], ('rollout', 'collected', 'learning', 'saved').index(gate['event'])


def snapshot(info):
    proc, trace, pid, cwd = info
    before = phase(trace)
    threads = {}

    def add(task, role):
        key = (role, *identity(task))
        data = list(map(int, (task/'schedstat').read_text().split()))
        if len(data) != 3 or min(data) < 0:
            raise ValueError('Invalid thread counters')
        threads[key] = data

    add(proc, 0)
    children = set()
    for task in (proc/'task').iterdir():
        try:
            children.update((task/'children').read_text().split())
            if task.name != proc.name and (task/'comm').read_text().startswith('pt_autograd'):
                add(task, 1)
        except FileNotFoundError:
            pass
    for n in children:
        child = Path('/proc')/n
        try:
            if identity(child)[2] != pid[0] or os.readlink(child/'cwd') != cwd:
                continue
            comm = (child/'comm').read_text().strip()
            if comm == 'bun':
                add(child, 2)
            elif comm == 'progress-e979':
                for thread in (child/'task').iterdir():
                    add(thread, 3)
        except (FileNotFoundError, ProcessLookupError):
            continue
    after = phase(trace)
    if identity(proc) != pid:
        raise ValueError('Replaced learner')
    return time.monotonic_ns(), before if before == after else None, threads


def difference(a, b):
    begin, gate, first = a
    end, last, second = b
    if not gate or gate != last or gate[1] == 3:
        return None
    totals = [[0]*4 for _ in range(4)]
    for key in first.keys() & second.keys():
        cpu, wait, scheduled = (y-x for x, y in zip(first[key], second[key], strict=True))
        if min(cpu, wait, scheduled) < 0:
            raise ValueError('Reversed scheduling counters')
        for k, value in enumerate((1, cpu, wait, scheduled)):
            totals[key[0]][k] += value
    if totals[0][0] != 1 or end <= begin:
        raise ValueError('Wrong main thread or time')
    return [*gate, (end-begin)//1000, *[[n, c//1000, w//1000, s] for n,c,w,s in totals]]


def sample(dirs, seconds):
    if not 5 <= seconds <= 80:
        raise ValueError('Limit samples to 5–80 seconds')
    group = learners(dirs)
    started, cpu = time.monotonic(), time.process_time()
    prior = [snapshot(l) for l in group]
    rows = []
    for tick in range(1, seconds+1):
        time.sleep(max(0., started+tick-time.monotonic()))
        current = [snapshot(l) for l in group]
        rows.append([difference(x, y) for x, y in zip(prior, current, strict=True)])
        prior = current
    if learners(dirs) != group:
        raise ValueError('Changed training assignment')
    return dict(start=started, end=time.monotonic(), cpu=time.process_time()-cpu, rows=rows)


if __name__ == '__main__':
    print(json.dumps(sample(sys.argv[1:3], int(sys.argv[3])), separators=(',', ':')))
