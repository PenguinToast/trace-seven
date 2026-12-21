"""E1027. Continue the four E991 AdamW streams on the E1021 registrations."""
from types import FunctionType

import cache_parents as source
from cache_parents import BASE, LANES, PROFILE, digest, require
from cache_registration import MID, ROUNDS, SEEDS, WORKLOADS, WORKLOAD_BYTES
import relay_rule as prior


ENTROPY = prior.ENTROPY
# Inherited high-rate slots, independent of the library used on this update.
TREATMENT = {'cache-a': 1, 'cache-b': 0}
PARENTS = 'd86019964cd87a81f47f83046a488519ae6395cca6be0d85100fa29c7746049f'


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown cache slot')
    return BASE * (2 if slot == TREATMENT[name] else 1)


# Use the original sealed course's checkpoint, workload, two-pass and
# teacher-free admission checks with the new independent chance streams.
def _course():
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
                require(pair[lane]['rate'] == rate(job, slot), 'Changed E991 rate')

    def admit(self, args, spec, raw, rounds):
        # Synthetic CPU rehearsals have their own verified fixture manifest.
        if args.device != 'cpu':
            require(PARENTS is not None and self.pin == PARENTS, 'Unexpected E991 endpoint manifest')
        return super().admit(args, spec, raw, rounds)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from cache_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from cache_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
