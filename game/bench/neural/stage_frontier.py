"""E973. Which parts of the direct verifier path limit accepted games per hour?

Sensitivity only. Keep the two on-policy streams, their gate sequence,
workload, repairs and contention fixed. Change all like stages together,
then measure the same blocks as the actual crossover. No candidate speed
is assumed to transfer from a standalone CPU test.
"""
from dataclasses import dataclass
import json
from math import fsum, isfinite

import cloud_ceiling as gates
from dual_report import require


@dataclass(frozen=True)
class Cost:
    step: gates.Step
    low: float
    high: float
    read: float
    inference: float
    repair: bool


def saves(rows, *, stage=0., upper=False, submit=0., phase='all', cut=0.):
    """Advance the next rollout only after its own previous learner saved."""
    require(0 <= stage <= 1 and 0 <= cut <= 1 and isfinite(submit) and submit >= 0
            and phase in ('all', 'read', 'inference', 'host', 'learner'), 'Unknown timing scenario')
    completed = [0., 0.]
    released = learner = 0.
    out = []
    for i, row in enumerate(rows):
        s = row.step
        lane = i % 2
        start = max(completed[lane]+s.ready, released)
        share = {'all': 1., 'read': row.read, 'inference': row.inference,
                 'host': 1.-row.inference, 'learner': 0.}[phase]
        scale = 1.-cut*share
        released = start + s.collector*scale
        # Charge the full hypothetical submission overhead even on a
        # repair. Only clean updates can reuse a background stage.
        ready = released + s.tail*scale + s.verify + submit + s.prepare
        reduction = 0. if row.repair else stage*(row.high if upper else row.low)
        duration = (s.learner-reduction) * (1.-cut if phase == 'learner' else 1.)
        require(duration >= 0, 'Staging exceeds learner')
        learner = max(learner, ready) + duration
        completed[lane] = learner
        out.append(learner)
    return out


def time_in(stamps, blocks, trim, *, rounds=8):
    end = 2*rounds - (3 if trim else 1)
    return fsum(stamps[2*b['start']+end] -
                stamps[2*b['start']+(1 if trim else -1)] for b in blocks)


def profile(rows, blocks, *, rounds=8):
    """Anchor changes at observed times to retain subsecond event skew."""
    require(rounds in (8, 16), 'Unknown crossover width')
    ordinary = saves(rows)
    base = [time_in(ordinary, blocks, t, rounds=rounds) for t in (False, True)]
    actual = [fsum(b[k] for b in blocks) for k in ('seconds', 'interior_s')]
    games = [len(blocks)*n*432 for n in (2*rounds, 2*rounds-4)]
    require(len(blocks)*rounds == 112 and max(abs(x-y) for x, y in zip(base, actual)) < 2.,
            'Save replay does not reproduce crossover')

    def rate(**kw):
        stamps = saves(rows, **kw)
        times = [observed + time_in(stamps, blocks, t, rounds=rounds) - raw
                 for t, (observed, raw) in enumerate(zip(actual, base))]
        require(min(times) > 0, 'Nonpositive save span')
        return [n*3600/s for n, s in zip(games, times)]

    # ABBA subintervals are differences of cumulative times, so their
    # response need not be monotone. Test every percentage point.
    def thresholds(**kw):
        values = {}
        for what in ('all', 'host', 'read', 'inference'):
            values[what] = next((pct for pct in range(101)
                                 if min(rate(phase=what, cut=pct/100, **kw)) >= 100_000), None)
        return values

    indices = [2*b['start']+i for b in blocks for i in range(2*rounds)]
    stage = dict(stage=.8, submit=.25)
    return dict(games=games, actual_s=actual, replay_s=base,
                repairs=sum(rows[i].repair for i in indices),
                games_h=dict(measured=rate(), free_learner=rate(phase='learner', cut=1.),
                             free_stage=rate(stage=1., upper=True), half_stage=rate(stage=.5),
                             reduced_stage=rate(**stage), reduced_stage_high=rate(upper=True, **stage),
                             reduced_stage_actor10=rate(phase='all', cut=.1, **stage),
                             reduced_stage_actor20=rate(phase='all', cut=.2, **stage)),
                needed_cut_pct=dict(now=thresholds(), reduced_stage=thresholds(**stage)))


def report(clock, files, phases, blocks, arm, *, rounds=8):
    steps, shutdown = gates.extract(clock)
    require(len(steps) == len(phases) == 480 and rounds in (8, 16)
            and [r['start'] for r in blocks] == list(range(16, 240, rounds)), 'Incomplete phase trial')
    rows = []
    for i, step in enumerate(steps):
        row = phases[(i % 2)*240+i//2]
        marker = json.loads(files[f'lane{i%2}/{i//2:04d}.ready.json'])
        arena = marker['upload']['arena']
        repair = marker['stage']['fallback']
        lo, hi = row['after_gate_low'], row['after_gate_high']
        run = arena['seconds']
        read, infer = arena['read_s']+arena['pack_s'], arena['inference_s']
        require(type(repair) is bool and repair == bool(marker['log'][0]['replayed'])
                and 0 <= lo <= hi <= step.learner and run > 0 and min(read, infer) >= 0
                and read+infer <= run, 'Unverified stage or actor timings')
        rows.append(Cost(step, lo, hi, read/run, infer/run, repair))
    baseline = saves(rows)
    require(abs(max(t+s for t, s in zip(baseline[-2:], shutdown)) - gates.elapsed(steps, shutdown)) < 1e-5,
            'Different refill or learner schedule')
    selected = [b for b in blocks if b[arm] is True]
    return profile(rows, selected, rounds=rounds)
