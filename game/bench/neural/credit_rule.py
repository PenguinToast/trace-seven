"""E978. Preserve the inherited rates while testing host staging within each lane."""
from types import FunctionType

import credit_parents as source
from credit_parents import BASE, LANES, PROFILE, digest, require
from credit_registration import MID, ROUNDS, SEEDS, WORKLOADS, WORKLOAD_BYTES
import relay_rule as prior

ENTROPY = prior.ENTROPY
# These slots denote the pre-existing higher learning rate, not the staging
# assignment. Both slots on a device receive the same staging treatment.
TREATMENT = {'credit-a': 1, 'credit-b': 0}
PARENTS = '3348aba074e022e05ea20a34791387bd8325bf5fb8ae45c3a1a5e777fc168f77'


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown credit slot')
    return BASE * (2 if slot == TREATMENT[name] else 1)


def _course():
    env = dict(vars(prior), SEEDS=SEEDS, TREATMENT=TREATMENT, source=source, rate=rate,
               LANES=LANES, PROFILE=PROFILE, BASE=BASE, ROUNDS=ROUNDS,
               WORKLOADS=WORKLOADS, WORKLOAD_BYTES=WORKLOAD_BYTES)
    return FunctionType(prior._course.__code__, env)()


_Base, checkpoint, check_workloads = _course()


class Course(_Base):
    def __init__(self, manifest, pin):
        require(pin == PARENTS, 'Unreviewed credit parents')
        super().__init__(manifest, pin)
        for job, pair in self.parents.items():
            for slot, lane in enumerate(LANES):
                require(pair[lane]['rate'] == rate(job, slot), 'Changed Stride rate')


def binding(manifest):
    Course(manifest, PARENTS)
    raw = f'''from credit_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from credit_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {PARENTS!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
