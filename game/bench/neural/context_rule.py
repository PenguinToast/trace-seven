"""E1047. Only the Runner registrations vary between matched arms."""
import context_parents as source
from context_parents import _bind, BASE, PARENTS, PROFILE, LANES, digest, require
from context_schedule import SEEDS, ROUNDS, MID, WORKLOADS, WORKLOAD_BYTES, TREATMENT, SMOKE
import tempo_rule as prior

ENTROPY = prior.ENTROPY


def rate(job, slot):
    require(job in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown context arm')
    return BASE


_job = _bind(prior._job, SEEDS=SEEDS)
checkpoint = _bind(prior.checkpoint, rate=rate)


def check_workloads(name, lane, raw, sibling, small):
    require(name in SEEDS and lane in LANES and type(small) is bool, 'Unknown context pair')
    slot = LANES.index(lane)
    pins = SMOKE if small else WORKLOADS
    require(digest(raw) == pins[f'{name}-{slot}'] and digest(sibling) == pins[f'{name}-{1-slot}'],
            'Wrong context workloads or arm order')


class Course:
    def __init__(self, manifest, pin):
        self.parents = source.decode(manifest, pin)
        self.previous = {p['workload'] for p in self.parents.values()}
        require(set(self.parents) == set(SEEDS) == set(TREATMENT) and len(self.previous) == 2
                and len(set(WORKLOADS.values()) | set(SMOKE.values())) == 8
                and self.previous.isdisjoint(WORKLOADS.values())
                and all(_job(pair[0]) == name and pair[0] not in {p['seed'] for p in self.parents.values()}
                        for name, pair in SEEDS.items()), 'Invalid context pairing')

    def assignment(self, seed, lane, workload):
        name = _job(seed)
        require(lane in LANES, 'Invalid context lane')
        key = f'{name}-{LANES.index(lane)}'
        require(workload in (WORKLOADS[key], SMOKE[key]), 'Wrong workload for this arm')
        return dict(
            parent=self.parents[name].copy(), seed=seed, workload=workload, rate=BASE,
            entropy=ENTROPY, shared=True)

    stage = _bind(prior.Course.stage, source=source, _job=_job)
    ppo_args = _bind(prior.Course.ppo_args, SEEDS=SEEDS)
    check_conversion = _bind(prior.Course.check_conversion, SEEDS=SEEDS, checkpoint=checkpoint)
    admit = _bind(prior.Course.admit, _job=_job, checkpoint=checkpoint, WORKLOAD_BYTES=WORKLOAD_BYTES,
                  check_workloads=check_workloads, source=source)


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from context_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from context_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
