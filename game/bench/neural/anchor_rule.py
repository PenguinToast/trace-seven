"""E1010. Compare historical policy KL with a zero-weight arm on identical training deals."""
from math import isfinite
import json
import anchor_parents as source
from anchor_parents import _bind, BASE, PROFILE, LANES, digest, require
from anchor_registration import SEEDS, ROUNDS, MID, WORKLOADS, WORKLOAD_BYTES
import tempo_rule as prior


TREATMENT = {'anchor-a': 1, 'anchor-b': 0}
ENTROPY = .003
BETA = .03
PARENTS = '46f47c97a1e19a509a17e85386f5c800b1dc74ee1a9e88767b6deeec92871b25'


def rate(job, slot):
    require(job in TREATMENT and type(slot) is int and slot in (0, 1), 'Unknown replay arm')
    return BASE


def coefficient(job, slot):
    rate(job, slot)
    return BETA if TREATMENT[job] == slot else 0.


_job = _bind(prior._job, SEEDS=SEEDS)
check_workloads = _bind(prior.check_workloads, SEEDS=SEEDS, WORKLOADS=WORKLOADS)
checkpoint = _bind(prior.checkpoint, rate=rate)


class Course:
    __init__ = _bind(prior.Course.__init__, SEEDS=SEEDS, WORKLOADS=WORKLOADS, TREATMENT=TREATMENT,
                     source=source, _job=_job)
    stage = _bind(prior.Course.stage, source=source, _job=_job)
    ppo_args = _bind(prior.Course.ppo_args, SEEDS=SEEDS)
    check_conversion = _bind(prior.Course.check_conversion, SEEDS=SEEDS, checkpoint=checkpoint)
    assignment = _bind(prior.Course.assignment, _job=_job, rate=rate)
    admit = _bind(prior.Course.admit, _job=_job, checkpoint=checkpoint, WORKLOAD_BYTES=WORKLOAD_BYTES,
                  check_workloads=check_workloads, source=source)

    def arms(self):
        return {(seed, LANES[slot]): (self.parents[job]['checkpoint'], coefficient(job, slot))
                for job, pair in SEEDS.items() for slot, seed in enumerate(pair)}


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from anchor_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from anchor_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
history_arms = course.arms()
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw


def check_chain(row, i, audit, previous):
    """Check the prior weight and checked final deal list even after weight retirement."""
    h = row['log'][-1]['history']
    require(digest(audit) == row['files']['.audit.json'], 'Changed replay referee artifact')
    checked = json.loads(audit)
    require(checked['streamed'] is True and set(checked['disputed']) <= set(checked['replayed'])
            and digest(source.canonical(checked['checked'])) == h['verdict'],
            'History does not match the accepted referee verdicts')
    if i:
        require(previous['log'][-1]['history']['cursor'] == i
                and h['parent'] == previous['files']['.pt'], 'Replay does not follow the previous weight')
    else:
        require(previous is None and h['parent'] == row['identity']['initial'], 'Wrong first replay policy')


def check_history(timer, job, slot, i):
    """Independently reconstruct both schedules from the recorded PPO step counts."""
    entry = timer['history']
    beta = coefficient(job, slot)
    hashes = [entry[k] for k in ('sha256', 'verdict', 'parent')]
    require(type(i) is int and 0 <= i < ROUNDS and set(entry) ==
            {'cursor', 'beta', 'size', 'parent', 'verdict', 'sha256', 'passes'}
            and type(entry['cursor']) is int and entry['cursor'] == i+1
            and type(entry['beta']) is float and entry['beta'] == beta
            and type(entry['size']) is int and 0 < entry['size'] < 32 << 20
            and all(source.original._hash(v) for v in hashes) and len(set(hashes)) == 3
            and (i or entry['parent'] == timer['warm_rate']['parent']['checkpoint'])
            and len(entry['passes']) == len(timer['ordered_ppo']['passes']) == 2,
            'Unexpected historical generation')
    for actual, epoch in zip(entry['passes'], timer['ordered_ppo']['passes'], strict=True):
        steps = epoch['backward']
        n = min(i, 8)*16
        refresh = max(min(steps, 2), (steps+15)//16) if i else 0
        require(type(steps) is int and steps > 0 and actual['steps'] == steps
                and actual['coefficient'] == beta and actual['scale'] == min(i, 8)/8
                and actual['blocks'] == max(refresh, min(n, 64*refresh))
                and len(actual['costs']) == refresh
                and all(type(cost) is float and isfinite(cost) and cost >= -1e-5 for cost in actual['costs']),
                'Wrong historical backward schedule')
    return entry
