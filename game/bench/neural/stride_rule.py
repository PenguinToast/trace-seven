"""E900. Preserve each E859 lineage, learning rate and two-pass recipe."""
from types import FunctionType

import relay_rule as previous
import stride_parents as source
from stride_parents import BASE, LANES, PROFILE, digest, require
from stride_registration import ROUNDS, SEEDS, WORKLOAD_BYTES, WORKLOADS


MID = ROUNDS // 2
ENTROPY = previous.ENTROPY
TREATMENT = {'stride-a': 1, 'stride-b': 0}


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown stride slot')
    return BASE * (2 if slot == TREATMENT[name] else 1)


def _course():
    """Reuse E859's course factory without mutating the live Relay reader."""
    env = dict(vars(previous), SEEDS=SEEDS, TREATMENT=TREATMENT, source=source, rate=rate,
               ROUNDS=ROUNDS, BASE=BASE, PROFILE=PROFILE, LANES=LANES,
               WORKLOADS=WORKLOADS, WORKLOAD_BYTES=WORKLOAD_BYTES)
    return FunctionType(previous._course.__code__, env)()


_InheritedCourse, checkpoint, check_workloads = _course()


class Course(_InheritedCourse):
    def __init__(self, manifest, pin):
        super().__init__(manifest, pin)
        for job, pair in self.parents.items():
            for slot, lane in enumerate(LANES):
                require(pair[lane]['rate'] == rate(job, slot), 'Changed E859 continuation rate')


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from stride_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from stride_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
