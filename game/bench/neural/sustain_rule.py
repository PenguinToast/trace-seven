"""E1148. Preserve E1100 rates, optimizer lineage and audited two-pass Scratch recipe."""
from types import FunctionType

import sustain_parents as source
from sustain_parents import BASE, LANES, PROFILE, digest, require
from sustain_registration import MID, ROUNDS, SEEDS, WORKLOADS, WORKLOAD_BYTES
import relay_rule as prior


ENTROPY = prior.ENTROPY
TREATMENT = {'sustain-a': 1, 'sustain-b': 0}
PARENTS = 'e8d45d4333b7e5c4a056025a2c750b59e92438d46710bc76a189ddbf0e7073fe'


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown Sustain slot')
    return BASE * (2 if slot == TREATMENT[name] else 1)


def _course():
    # Reuse the frozen worker gates without importing the E1100 operator.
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
                require(pair[lane]['rate'] == rate(job, slot), 'Changed E1100 rate')

    def admit(self, args, spec, raw, rounds):
        if args.device != 'cpu':
            require(PARENTS and self.pin == PARENTS, 'Unexpected E1100 endpoint manifest')
        return super().admit(args, spec, raw, rounds)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from sustain_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from sustain_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
