"""E1304. Same E1276 training recipe, new registrations, shuffles and policy seeds."""
import cadence_parents as source
from cadence_parents import BASE, LANES, PARENTS, PROFILE, digest, require, _bind
from cadence_registration import MID, ROUNDS, SEEDS, SMOKE, TREATMENT, WORKLOADS, WORKLOAD_BYTES
import sequence_gate
import sequence_rule as first
from sequence_rule import ENTROPY, forecast_mode


verify = _bind(sequence_gate.verify, ROUNDS=ROUNDS, SEEDS=SEEDS, SMOKE=SMOKE, WORKLOADS=WORKLOADS)
rate = _bind(first.rate, SEEDS=SEEDS)
_job = _bind(first._job, SEEDS=SEEDS)
_check_workloads = _bind(first._check_workloads, SEEDS=SEEDS, WORKLOADS=WORKLOADS)
check_workloads = _bind(first.check_workloads, _check_workloads=_check_workloads, SMOKE=SMOKE)
checkpoint = _bind(first.checkpoint, rate=rate)


class Course(first.Course):
    __init__ = _bind(first.Course.__init__, SEEDS=SEEDS, ROUNDS=ROUNDS, WORKLOADS=WORKLOADS,
                     TREATMENT=TREATMENT, source=source, _job=_job)
    stage = _bind(first.Course.stage, source=source, _job=_job)
    ppo_args = _bind(first.Course.ppo_args, _job=_job)
    assignment = _bind(first.Course.assignment, _job=_job, TREATMENT=TREATMENT)
    admit = _bind(first.Course.admit, _job=_job, checkpoint=checkpoint, WORKLOAD_BYTES=WORKLOAD_BYTES,
                  check_workloads=check_workloads, source=source, ROUNDS=ROUNDS)
    _conversion = _bind(first.Course._conversion, _job=_job, ROUNDS=ROUNDS)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from cadence_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT, forecast_mode, verify
from cadence_parents import restore

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
