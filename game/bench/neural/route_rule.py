"""E1174. Fix the optimizer schedule on all four actor streams."""
import route_parents as source
from route_parents import _bind, BASE, PARENTS, LANES, PROFILE, digest, require
from route_registration import SEEDS, ROUNDS, MID, WORKLOADS, WORKLOAD_BYTES
from route_registration import TREATMENT
import tempo_rule as prior

ENTROPY = prior.ENTROPY


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unexpected routing arm')
    return BASE


def _job(seed):
    hits = [name for name, seeds in SEEDS.items() if seed in seeds]
    require(type(seed) is int and len(hits) == 1, 'Expected a unique Scratch stream')
    return hits[0]


check_workloads = _bind(prior.check_workloads, SEEDS=SEEDS, WORKLOADS=WORKLOADS)
checkpoint = _bind(prior.checkpoint, rate=rate)


class Course:
    __init__ = _bind(prior.Course.__init__, SEEDS=SEEDS, WORKLOADS=WORKLOADS, TREATMENT=TREATMENT,
                     source=source, _job=_job)
    stage = _bind(prior.Course.stage, source=source, _job=_job)
    ppo_args = _bind(prior.Course.ppo_args, SEEDS=SEEDS)
    check_conversion = _bind(prior.Course.check_conversion, SEEDS=SEEDS, checkpoint=checkpoint)
    _assignment = _bind(prior.Course.assignment, _job=_job, rate=rate)

    def assignment(self, seed, lane, workload):
        require(lane in LANES and SEEDS[_job(seed)][LANES.index(lane)] == seed, 'Wrong route lane')
        return self._assignment(seed, lane, workload)

    admit = _bind(prior.Course.admit, _job=_job, checkpoint=checkpoint, WORKLOAD_BYTES=WORKLOAD_BYTES,
                  check_workloads=check_workloads, source=source)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from route_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from route_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
