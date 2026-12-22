"""E1239. Preserve E1201 rates, optimizer lineage and audited two-pass Scratch recipe."""
from types import FunctionType

import reach_parents as source
from reach_parents import BASE, LANES, PROFILE, digest, require
from reach_registration import MID, ROUNDS, SEEDS, WORKLOADS, WORKLOAD_BYTES
import relay_rule as prior


ENTROPY = prior.ENTROPY
TREATMENT = {'reach-a': 1, 'reach-b': 0}
PARENTS = source.PARENTS


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown Reach slot')
    return BASE * (2 if slot == TREATMENT[name] else 1)


def _course():
    # Reuse the frozen worker gates without importing the E1201 operator.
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
                require(pair[lane]['rate'] == rate(job, slot), 'Changed E1201 rate')

    def admit(self, args, spec, raw, rounds):
        if args.device != 'cpu':
            require(PARENTS and self.pin == PARENTS, 'Unexpected E1201 endpoint manifest')
        return super().admit(args, spec, raw, rounds)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from reach_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from reach_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
