"""E1351. Fork each base-rate Summit optimizer into two matched Runner credit arms."""
import json
import sys

from tempo_parents import BASE, LANES, PROFILE, WORKER, canonical, digest, require, original, prior, _bind
import tempo_rule as paired
from outlook_registration import SEEDS, ROUNDS, MID, WORKLOADS, WORKLOAD_BYTES, SMOKE, TREATMENT

# Fill only after review(attempt) authenticates the full Summit handoff.
PARENTS = '87fb018522cb0a676ca7e60312c7ceb1e7454f64b2683036bc93750fec838b66'
STREAMS = {
    'outlook-a': ('summit-a', 0, 1907, '82613ca58c63bdd842f2b372f070b273340ef68dd6c25eb07f786e49110637c9'),
    'outlook-b': ('summit-b', 1, 1933, 'df7f147745679910b9b3a6e5ba9a0039b0f93cce20188527597d42886e842071'),
}

_check = _bind(original._check, STREAMS=STREAMS)
_decode = _bind(original.decode, STREAMS=STREAMS, _check=_check)
admit = _bind(original.admit, _check=_check)
_source = _bind(original._source, STREAMS=STREAMS)
_restore = _bind(prior.restore, _check=_check, _source=_source)


def decode(raw, pin):
    require(PARENTS and pin == PARENTS, 'Expected the reviewed Outlook parent manifest')
    return _decode(raw, pin)


def _select(attempt):
    """Operator only. Select A0 and B1 from the sealed four-lane Summit handoff."""
    import traverse_parents as course
    manifest, blobs = course.seal(attempt)
    starts = course.decode(manifest, course.PARENTS)
    doc = json.loads(manifest)
    doc['parents'], weights = {}, {}
    for job, (_, slot, _, _) in STREAMS.items():
        key, lane = 'traverse-'+job[-1], LANES[slot]
        weights[job] = blobs[key][lane]
        doc['parents'][job] = admit(starts[key][lane], job, weights[job])
    raw = canonical(doc)
    _decode(raw, digest(raw))
    return raw, weights


def review(attempt):
    raw, _ = _select(attempt)
    return dict(PARENTS=digest(raw), parents=json.loads(raw)['parents'])


def seal(attempt):
    require(PARENTS, 'Expected the reviewed Outlook parent manifest')
    raw, weights = _select(attempt)
    decode(raw, digest(raw))
    return raw, weights


def restore(model, opt, state, args, record):
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == record['parent']['rate'] == BASE and 'forecast' not in record,
            'Unexpected Outlook assignment')
    _restore(model, opt, state, args, record)


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown Outlook arm')
    return BASE


ENTROPY = paired.ENTROPY
source = sys.modules[__name__]
_job = _bind(paired._job, SEEDS=SEEDS)
_check_workloads = _bind(paired.check_workloads, SEEDS=SEEDS, WORKLOADS=WORKLOADS)
checkpoint = _bind(paired.checkpoint, rate=rate)


def check_workloads(name, lane, raw, sibling, small):
    _check_workloads(name, lane, raw, sibling, small)
    if small:
        require(digest(raw) == SMOKE[name+'-0'] == SMOKE[name+'-1'], 'Changed Outlook rehearsal')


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
    raw = f'''from outlook_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT, restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
