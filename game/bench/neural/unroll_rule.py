"""E1278. One teacher-free Reach optimizer per pair, with no new player features."""
import json
import sys

from tempo_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, original, prior, _bind
import tempo_rule as paired
from unroll_registration import SEEDS, ROUNDS, MID, WORKLOADS, WORKLOAD_BYTES, SMOKE, TREATMENT

PARENTS = 'fe9f5b3df27a0782211d3e93e31479b1416fe627aad19cd4d28480e26bae3e40'
STREAMS = {
    'unroll-a': ('reach-a', 0, 1787, '01643ee3af6e8791bd3273238c46ecf22388a97159caf10950f9ebb032e3b97f'),
    'unroll-b': ('reach-b', 1, 1811, 'c3accb508a90f9c8db8ae6f9018435acab52becf3362f10d3aa44436570696ab'),
}

_check = _bind(original._check, STREAMS=STREAMS)
_decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(pin == PARENTS, 'Wrong Reach origins')
    return _decode(raw, pin)


def seal(attempt):
    """Operator only. Recover and revalidate the original Reach optimizer histories."""
    import ascent_parents as course
    manifest, blobs = course.seal(attempt)
    starts = course.decode(manifest, course.PARENTS)
    doc = json.loads(manifest)
    doc['parents'], weights = {}, {}
    for job, (_, slot, _, _) in STREAMS.items():
        key, lane = 'ascent-'+job[-1], LANES[slot]
        weights[job] = blobs[key][lane]
        doc['parents'][job] = admit(starts[key][lane], job, weights[job])
    raw = canonical(doc)
    decode(raw, digest(raw))
    return raw, weights


def restore(model, opt, state, args, record):
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == record['parent']['rate'] == BASE and 'forecast' not in record,
            'Unexpected Unroll assignment')
    _restore(model, opt, state, args, record)


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown Unroll arm')
    return BASE


ENTROPY = paired.ENTROPY
source = sys.modules[__name__]
_job = _bind(paired._job, SEEDS=SEEDS)
_check_workloads = _bind(paired.check_workloads, SEEDS=SEEDS, WORKLOADS=WORKLOADS)
checkpoint = _bind(paired.checkpoint, rate=rate)


def check_workloads(name, lane, raw, sibling, small):
    _check_workloads(name, lane, raw, sibling, small)
    if small:
        require(digest(raw) == SMOKE[name+'-0'] == SMOKE[name+'-1'], 'Changed Unroll rehearsal')


class Course:
    __init__ = _bind(paired.Course.__init__, SEEDS=SEEDS, ROUNDS=ROUNDS, WORKLOADS=WORKLOADS,
                     TREATMENT=TREATMENT, source=source, _job=_job)
    stage = _bind(paired.Course.stage, source=source, _job=_job)
    ppo_args = _bind(paired.Course.ppo_args, SEEDS=SEEDS)
    check_conversion = _bind(paired.Course.check_conversion, SEEDS=SEEDS, checkpoint=checkpoint, ROUNDS=ROUNDS)
    assignment = _bind(paired.Course.assignment, _job=_job, rate=rate)
    admit = _bind(paired.Course.admit, _job=_job, checkpoint=checkpoint, WORKLOAD_BYTES=WORKLOAD_BYTES,
                  check_workloads=check_workloads, source=source, ROUNDS=ROUNDS)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from unroll_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT, restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
