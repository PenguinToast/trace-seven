"""E1293. Keep Ascent's two-pass recipe and inherited learning rates in Summit."""
from types import FunctionType

import relay_rule as prior
import summit_parents as source
from summit_parents import BASE, LANES, PROFILE, digest, require
from summit_registration import MID, ROUNDS, SEEDS, WORKLOADS, WORKLOAD_BYTES


ENTROPY = prior.ENTROPY
TREATMENT = {'summit-a': 1, 'summit-b': 0}
PARENTS = source.PARENTS


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown Summit slot')
    return BASE * (2 if slot == TREATMENT[name] else 1)


def _course():
    # The learner overlay contains the signed E859 modules, independent of
    # all intervening courses. Bind its admission and PPO checks locally.
    require(tuple(SEEDS) == tuple(TREATMENT) and MID * 2 == ROUNDS == prior.ROUNDS,
            'Changed Summit assignment')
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
                require(pair[lane]['rate'] == rate(job, slot), 'Changed inherited rate')

    def admit(self, args, spec, raw, rounds):
        if args.device != 'cpu':
            require(source.PARENTS and self.pin == source.PARENTS, 'Unexpected endpoint manifest')
        return super().admit(args, spec, raw, rounds)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from summit_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from summit_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
