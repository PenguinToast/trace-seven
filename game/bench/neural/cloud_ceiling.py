"""E796. Which host or GPU phase could close the measured E770 gap?

Use cloud_ceiling.py ATTEMPT. Reconstruct the accepted update clocks.
Hold workload, gate order and all unmodified durations fixed. The no-refill-
wait bound deliberately removes a real dependency. Never run it as a policy.
"""
import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_phases
from dual_report import require
import group_clock


@dataclass(frozen=True)
class Step:
    ready: float
    collector: float
    tail: float
    verify: float
    prepare: float
    learner: float


def extract(clock):
    steps = {}
    shut = []
    for slot, run in enumerate(clock['runs']):
        last = clock['start']
        events = iter(run['events'])
        for i, (r, c, p, s) in enumerate(zip(events, events, events, events, strict=True)):
            require(r['index'] == 2*i+slot, 'Swapped recorder')
            w = c['early']
            end = max(c['clock'], w['primary_end'])
            parts = (r['clock']-r['wait_s']-last, c['clock']-r['clock'], end-c['clock'],
                     w['verified']-end, p['clock']-p['wait_s']-w['verified'], s['clock']-p['clock'])
            require(min(parts) >= -.001, 'Negative recorded work')
            steps[r['index']] = Step(*(max(t, 0.) for t in parts))
            last = s['clock']
        shut.append(run['finish_s'])
    return [steps[i] for i in range(len(steps))], shut


def elapsed(steps, shut, *, remove_refill=False, **changes):
    """Serialize wide collection and optimizer work independently.

    Verification here includes credit. The learner gate covers resident
    staging, both PPO passes and saving. A second wide
    collector can start at release. The third still needs clearance
    from the first. Ordinarily its own previous save implies that.
    """
    require(steps and len(steps) % 2 == 0 and len(shut) == 2
            and set(changes) <= {'collector', 'tail', 'verify', 'prepare', 'learner'}
            and all(0 <= x <= 1 for x in changes.values()), 'Bad clock scenario')
    saved = [0., 0.]
    verified = [0., 0.]
    released = learner = 0.
    for i, step in enumerate(steps):
        lane = i % 2
        own = 0. if remove_refill else saved[lane]
        start = max(own+step.ready, released, verified[lane])
        released = start + step.collector*changes.get('collector', 1.)
        verified[lane] = (released + step.tail*changes.get('tail', 1.)
                          + step.verify*changes.get('verify', 1.))
        prepared = verified[lane] + step.prepare*changes.get('prepare', 1.)
        learner = max(prepared, learner) + step.learner*changes.get('learner', 1.)
        saved[lane] = learner
    return max(t+s for t, s in zip(saved, shut, strict=True))


def diagnose(clock):
    steps, shut = extract(clock)
    seconds = clock['end']-clock['start']
    base = elapsed(steps, shut)
    require(len(steps) == 80 and 0 <= seconds-base < 2., 'Gate reconstruction error')
    target = 80*432*3600/100000

    def rate(**kw):
        return round(80*432*3600/elapsed(steps, shut, **kw))

    def minimum(names):
        def estimate(fraction):
            return elapsed(steps, shut, **dict.fromkeys(names, 1.-fraction))
        if estimate(1.) > target:
            return None
        low, high = 0., 1.
        for _ in range(30):
            x = (low+high)/2
            if estimate(x) > target:
                low = x
            else:
                high = x
        return round(100*high, 2)
    actor = ['collector', 'tail']
    return dict(measured_s=seconds, replay_s=base, games_h=dict(
        original=rate(), no_refill_wait=rate(remove_refill=True),
        instantaneous_learner=rate(learner=0.), instantaneous_tail=rate(tail=0.),
        instantaneous_verify_and_prepare=rate(verify=0., prepare=0.),
        half_actor=rate(collector=.5, tail=.5)),
        percent_cut_for_target=dict(actor=minimum(actor), learner=minimum(['learner']),
                                    both=minimum(actor+['learner']),
                                    before_learning=minimum(actor+['verify', 'prepare'])))


def report(attempt):
    require(attempt.parent.name == group_clock.MECHANICS, 'Expected E770')
    verified = json.loads((attempt/'mechanics.verified.json').read_bytes())
    return {device['job']: diagnose(clock)
            for device, clock, _ in curve_phases.verified_devices(attempt, verified)}


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    print(json.dumps(report(p.parse_args().attempt), allow_nan=False))
