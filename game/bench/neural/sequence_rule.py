"""E1276. Fixed-rate, teacher-free, matched order-head probe vs shared training."""
import sequence_parents as source
from sequence_parents import _bind, BASE, PARENTS, LANES, PROFILE, digest, require
from sequence_registration import SEEDS, ROUNDS, MID, WORKLOADS, WORKLOAD_BYTES, SMOKE, TREATMENT
import tempo_rule as prior

ENTROPY = prior.ENTROPY
forecast_mode = prior.pair.forecast_mode


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown Sequence arm')
    return BASE


_job = _bind(prior._job, SEEDS=SEEDS)
_check_workloads = _bind(prior.check_workloads, SEEDS=SEEDS, WORKLOADS=WORKLOADS)
checkpoint = _bind(prior.checkpoint, rate=rate)


def check_workloads(name, lane, raw, sibling, small):
    _check_workloads(name, lane, raw, sibling, small)
    if small:
        require(digest(raw) == SMOKE[name+'-0'] == SMOKE[name+'-1'], 'Changed Sequence rehearsal')


class Course:
    __init__ = _bind(prior.Course.__init__, SEEDS=SEEDS, ROUNDS=ROUNDS, WORKLOADS=WORKLOADS,
                     TREATMENT=TREATMENT, source=source, _job=_job)
    stage = _bind(prior.Course.stage, source=source, _job=_job)
    ppo_args = _bind(prior.pair.Course.ppo_args, _job=_job)
    assignment = _bind(prior.pair.Course.assignment, _job=_job, TREATMENT=TREATMENT)
    admit = _bind(prior.Course.admit, _job=_job, checkpoint=checkpoint, WORKLOAD_BYTES=WORKLOAD_BYTES,
                  check_workloads=check_workloads, source=source, ROUNDS=ROUNDS)
    _conversion = _bind(prior.pair.Course.check_conversion, _job=_job, ROUNDS=ROUNDS)

    def check_conversion(self, folder, saved, meta, count, switch):
        self._conversion(folder, saved, meta, count, switch)
        require(meta['forecast'].get('target') == 'E1272/order', 'Wrong auxiliary checkpoint')


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from sequence_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT, forecast_mode
from sequence_parents import restore
from sequence_gate import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
