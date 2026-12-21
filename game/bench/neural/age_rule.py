"""E1115. Fix the optimizer schedule across both decision-clock arms."""
import age_parents as source
from age_parents import _bind, BASE, PARENTS, LANES, PROFILE, digest, require
from age_registration import SEEDS, ROUNDS, MID, WORKLOADS, WORKLOAD_BYTES
from age_registration import TREATMENT
import tempo_rule as prior

ENTROPY = prior.ENTROPY


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unexpected decision-clock arm')
    return BASE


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


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from age_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from age_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
