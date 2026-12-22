"""E1268. Continue both Reach rates with the E859 two-pass admission checks."""
from types import FunctionType

import ascent_parents as source
from ascent_parents import BASE, LANES, PROFILE, digest, require
import ascent_registration as registration
from ascent_registration import MID, ROUNDS, SEEDS, WORKLOADS, WORKLOAD_BYTES
import relay_rule as prior


ENTROPY = prior.ENTROPY
TREATMENT = {'ascent-a': 1, 'ascent-b': 0}
PARENTS = source.PARENTS


def continuation(parents, schedule, treatment):
    """Bind the frozen E859 recipe without changing another course's globals."""
    require(tuple(schedule.SEEDS) == tuple(treatment) and tuple(treatment.values()) == (1, 0)
            and schedule.MID * 2 == schedule.ROUNDS == prior.ROUNDS, 'Changed sustained baseline')

    def rate(name, slot):
        require(name in schedule.SEEDS and type(slot) is int and slot in (0, 1), 'Unknown continuation slot')
        return parents.BASE * (2 if slot == treatment[name] else 1)

    env = dict(vars(prior), SEEDS=schedule.SEEDS, TREATMENT=treatment, source=parents, rate=rate,
               LANES=parents.LANES, PROFILE=parents.PROFILE, BASE=parents.BASE, ROUNDS=schedule.ROUNDS,
               WORKLOADS=schedule.WORKLOADS, WORKLOAD_BYTES=schedule.WORKLOAD_BYTES)
    base, checkpoint, check_workloads = FunctionType(prior._course.__code__, env)()

    class Course(base):
        def __init__(self, manifest, pin):
            super().__init__(manifest, pin)
            self.pin = pin
            for job, pair in self.parents.items():
                for slot, lane in enumerate(parents.LANES):
                    require(pair[lane]['rate'] == rate(job, slot), 'Changed inherited rate')

        def admit(self, args, spec, raw, rounds):
            if args.device != 'cpu':
                require(parents.PARENTS and self.pin == parents.PARENTS, 'Unexpected endpoint manifest')
            return super().admit(args, spec, raw, rounds)

    return Course, rate, checkpoint, check_workloads


Course, rate, checkpoint, check_workloads = continuation(source, registration, TREATMENT)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from ascent_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from ascent_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
