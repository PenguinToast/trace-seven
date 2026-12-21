"""E1100. Keep each E1027 learner's rate, optimizer and two-pass Scratch recipe."""
from types import FunctionType

import sweep_parents as source
from sweep_parents import BASE, LANES, PROFILE, digest, require
from sweep_registration import MID, ROUNDS, SEEDS, WORKLOADS, WORKLOAD_BYTES
import relay_rule as prior


ENTROPY = prior.ENTROPY
TREATMENT = {'sweep-a': 1, 'sweep-b': 0}
PARENTS = '1b29fd4f8158070d0f6d0e078bc8adf0515a1cdaea72ab8bcba1066f2f466d34'


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown sweep slot')
    return BASE * (2 if slot == TREATMENT[name] else 1)


def _course():
    # Bind the original worker gates without changing the historical reader.
    env = dict(vars(prior), SEEDS=SEEDS, TREATMENT=TREATMENT, source=source, rate=rate,
               LANES=LANES, PROFILE=PROFILE, BASE=BASE, ROUNDS=ROUNDS,
               WORKLOADS=WORKLOADS, WORKLOAD_BYTES=WORKLOAD_BYTES)
    return FunctionType(prior._course.__code__, env)()


_Base, checkpoint, check_workloads = _course()


class Course(_Base):
    def __init__(self, manifest, pin):
        super().__init__(manifest, pin)
        self.pin = pin
        for job, pair in self.parents.items():
            for slot, lane in enumerate(LANES):
                require(pair[lane]['rate'] == rate(job, slot), 'Changed E1027 rate')

    def admit(self, args, spec, raw, rounds):
        # CPU rehearsals can use a separate fixture with the same authenticated lineages.
        if args.device != 'cpu':
            require(self.pin == PARENTS, 'Unexpected E1027 endpoint manifest')
        return super().admit(args, spec, raw, rounds)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from sweep_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from sweep_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
