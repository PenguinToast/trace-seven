"""E1013. Attribute stable learner and child CPU intervals to E991 gate phases.

Run credit_scheduler.py FILE [FILE ...] on the operator. The collected
phase includes the tail, audit, credit and potential waits for admission
to the learner. Do not interpret it as pure staging. The peer analysis
excludes intervals in which the sibling changed phase.
"""
from collections import defaultdict
from hashlib import sha256
import json
import math
from pathlib import Path
import sys


LAUNCH = 'c084e494cc3b5da4565a67b08cdc9833cee6298fb9279d6509a48248dd460e7e'
ROLES = ('main', 'autograd', 'referee', 'actor')
GATES = ('rollout', 'collected', 'learning')


def require(ok):
    if not ok:
        raise ValueError('Inconsistent E991 scheduler record')


def assigned(device, i):
    require(device in (0, 1) and type(i) is int and 16 <= i < 240)
    return 'overlap' if ((i-16)//8 % 4 in (1, 2)) != bool(device) else 'ordinary'


def validate(data, source):
    require(data['launch'] == LAUNCH and data['source'] == source
            and all(math.isfinite(data[k]) for k in ('start', 'end', 'cpu'))
            and 0 < data['cpu'] < data['end']-data['start']
            and 5 <= len(data['rows']) <= 80
            and abs(data['end']-data['start']-len(data['rows'])) < 2)
    previous = [(-1, -1)]*4
    for row in data['rows']:
        require(len(row) == 4)
        for lane, sample in enumerate(row):
            if sample is None:
                continue
            index, phase, elapsed, *roles = sample
            require(all(type(x) is int for x in (index, phase, elapsed))
                    and 32 <= index < 480 and index%2 == lane%2
                    and 0 <= phase < 3 and (index, phase) >= previous[lane]
                    and 0 < elapsed <= 3_000_000 and len(roles) == 4 and roles[0][0] == 1)
            for role, counters in enumerate(roles):
                require(len(counters) == 4 and all(type(n) is int and n >= 0 for n in counters)
                        and (counters[0] or not any(counters)))
                require(role != 2 or counters[0] <= 12)
            previous[lane] = index, phase
    return data


def summary(rows):
    totals = defaultdict(lambda: [0]*6)
    for sample in rows:
        _, _, elapsed, *roles = sample
        for name, (threads, cpu, wait, switches) in zip(ROLES, roles, strict=True):
            if not threads:
                continue
            if name == 'referee' and threads != 12:
                continue
            totals[name] = [a+b for a, b in zip(totals[name], (1, elapsed, threads*elapsed, cpu, wait, switches))]
    return {name: dict(n=n, wall_s=wall/1e6, cores=cpu/wall, ready_cores=wait/wall,
                       running_pct=100*cpu/exposure, ready_pct=100*wait/exposure,
                       runnable_delay_pct=100*wait/(cpu+wait) if cpu+wait else None,
                       times_scheduled_per_s=1e6*switches/exposure)
            for name, (n, wall, exposure, cpu, wait, switches) in sorted(totals.items())}


def report(items, source):
    ordered = sorted([validate(d, source) for d in items], key=lambda d: d['start'])
    require(ordered and all(a['end'] <= b['start'] for a, b in zip(ordered, ordered[1:])))
    sets = defaultdict(list)
    coverage = defaultdict(set)
    for data in ordered:
        for row in data['rows']:
            for lane, sample in enumerate(row):
                if sample is None:
                    continue
                device = lane//2
                index, k = sample[:2]
                stage = GATES[k]
                arm = assigned(device, index//2)
                coverage[device].add(index//2)
                for key in (stage, f'{stage}/{arm}', f'{stage}/{arm}/{device}'):
                    sets[key].append(sample)
                sibling = row[lane^1]
                if stage == 'rollout' and sibling:
                    # Classify by the sibling's actual assignment at a boundary.
                    peer = assigned(device, sibling[0]//2)
                    sets[f'peer/{GATES[sibling[1]]}/{peer}'].append(sample)
    require(set(coverage) == {0, 1})
    return dict(seconds=sum(len(d['rows']) for d in ordered), cpu_s=sum(d['cpu'] for d in ordered),
                coverage={k: sorted(v) for k,v in coverage.items()},
                groups={key: summary(value) for key, value in sorted(sets.items())})


if __name__ == '__main__':
    pin = sha256(Path(__file__).with_name('credit_schedstat.py').read_bytes().replace(b'\r\n', b'\n')).hexdigest()
    print(json.dumps(report([json.loads(Path(p).read_bytes()) for p in sys.argv[1:]], pin), allow_nan=False))
