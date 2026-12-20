"""E859. Keep the course and optimizer checks from E851 for a new registration cycle.

Both rates stay assigned to the same lineages. Matchups and shuffle streams
advance. The operator and isolated learner bind the same immutable recipe.
"""
from types import FunctionType

import circuit_rule as previous
import relay_parents as source
from relay_parents import BASE, LANES, PROFILE, digest, require
from relay_registration import ROUNDS, WORKLOAD_BYTES, WORKLOADS


SEEDS = {'relay-a': (1427, 1429), 'relay-b': (1433, 1439)}
TREATMENT = {'relay-a': 1, 'relay-b': 0}
MID = ROUNDS // 2
ENTROPY = previous.ENTROPY


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown relay slot')
    return BASE * (2 if slot == TREATMENT[name] else 1)


# Share E851's complete validation, including the smoke recipe, without
# mutating its module (the operator must be able to inspect both cycles).
def _course():
    require((ROUNDS, BASE, PROFILE, LANES) == (previous.ROUNDS, previous.BASE, previous.PROFILE, previous.LANES),
            'Incompatible sustained course')
    env = dict(vars(previous), SEEDS=SEEDS, TREATMENT=TREATMENT, source=source, rate=rate,
               WORKLOADS=WORKLOADS, WORKLOAD_BYTES=WORKLOAD_BYTES)

    def bind(fn):
        return FunctionType(fn.__code__, env, fn.__name__, fn.__defaults__)

    env['checkpoint'] = bind(previous.checkpoint)
    env['check_workloads'] = bind(previous.check_workloads)

    class Course:
        __init__ = bind(previous.Course.__init__)
        assignment = bind(previous.Course.assignment)
        stage = bind(previous.Course.stage)
        admit = bind(previous.Course.admit)
        ppo_args = bind(previous.Course.ppo_args)
        check_conversion = bind(previous.Course.check_conversion)

    return Course, env['checkpoint'], env['check_workloads']


Course, checkpoint, check_workloads = _course()


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from relay_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from relay_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
