"""Validate an uninterrupted E348 two-learner GPU clock after both lane audits."""
import json
import math


PHASES = ('rollout', 'collected', 'learning', 'saved')
ROUNDS = 4
# Reservations are sampled *before* raising the learner cap and after trimming.
# The worker checks the actual visible device size. This is a 4090 upper bound.
MAX_RESERVED = .26 * (24 << 30)
EPS = 1e-5


def _require(ok, reason):
    if not ok:
        raise ValueError('Invalid duplex clock: ' + reason)


def _number(x):
    _require(type(x) in (int, float) and math.isfinite(x) and x >= 0, 'invalid duration or stamp')
    return x


def _equal(x, expected):
    return math.isclose(_number(x), expected, rel_tol=1e-12, abs_tol=1e-8)


def _commit(raw, start, previous, phases, wait):
    """Bound the native timer's unlogged start using the surrounding gates.

    StreamAudit opens after the timer starts. Resident enters after credit,
    and both collected and learning occur inside staging. The marker is
    timestamped after native save but before the saved gate is released.
    """
    marker = json.loads(raw)
    rollout, collected, learning, saved = phases
    wall = _number(marker['wall_s'])
    commit = start + wall
    _require(_number(marker['segment']) == start and learning <= commit <= saved,
             'marker outside this learning window')
    timer = marker['log'][-1]
    first = _number(timer['rollout_s']) + _number(timer['credit_s'])
    staged = first + _number(timer['staging_s'])
    total = _number(timer['total_s'])
    epochs = timer['epochs_s']
    _require(len(epochs) == 2 and all(_number(t) > 0 for t in epochs)
             and _equal(total, staged + sum(epochs) + _number(timer['save_s'])), 'learner timers')
    lower = max(previous, learning - staged)
    upper = min(rollout - wait, collected - first, commit - total)
    _require(lower <= upper + EPS, 'inconsistent learner and gate clocks')
    return wall


def verify(clock, files, runs, *, rounds=ROUNDS):
    """Count both children's accepted work once over the coordinator's full wall."""
    start, end = _number(clock['start']), _number(clock['end'])
    seconds = end - start
    unix = _number(clock['unix_start'])
    _require(clock['mode'] == 'overlap' and len(clock['runs']) == 2
             and set(runs) == {'lane0', 'lane1'}, 'expected two GPU learners')
    _require(0 < start < end and 0 < unix < _number(clock['unix_end'])
             and abs(clock['unix_end'] - unix - seconds) < .1, 'inconsistent Unix anchors')
    spans = {}
    previous_launch = start
    for slot, child in enumerate(clock['runs']):
        lane = f'lane{slot}'
        stats = runs[lane]
        _require(all(type(child[k]) is int for k in ('slot', 'start_iteration', 'end_iteration'))
                 and (child['slot'], child['start_iteration'], child['end_iteration']) == (slot, 0, rounds)
                 and (stats['segments'], stats['updates'], stats['epochs']) == (1, rounds, 2)
                 and stats['games'] == rounds * 432
                 and type(stats['decisions']) is int and stats['decisions'] > 0,
                 'restarted or incomplete child')
        events = child['events']
        _require(len(events) == rounds * len(PHASES), 'incomplete phase count')
        launch = (_number(events[0]['clock']) - _number(events[0]['wait_s'])
                  - _number(child['startup_s']))
        _require(launch >= previous_launch - EPS, 'invalid launch order')
        previous_launch = previous = launch
        for i in range(rounds):
            index = 2*i + slot
            block = events[4*i:4*i+4]
            stamps = []
            for event, phase in zip(block, PHASES, strict=True):
                stamp = _number(event['clock'])
                wait = _number(event['wait_s'])
                reserved = event['reserved']
                _require(type(event['index']) is int and event['index'] == index
                         and event['event'] == phase, 'wrong gate order')
                _require(type(reserved) is int and 0 < reserved <= MAX_RESERVED, 'GPU reservation')
                before = stamps[-1] if stamps else previous
                _require(before < stamp <= end and wait <= stamp-before+EPS
                         and (not wait or index and phase in ('rollout', 'learning')), 'gate time or wait')
                stamps.append(stamp)
            spans[index] = stamps
            wall = _commit(files[f'{lane}/{i:04d}.ready.json'], start, previous, stamps, block[0]['wait_s'])
            previous = stamps[-1]
        _require(wall == stats['wall_s'] and previous + _number(child['finish_s']) <= end + EPS
                 and _equal(child['wait_s'], sum(e['wait_s'] for e in events)), 'child wall or waits')

    for i in range(1, 2*rounds):
        _require(spans[i-1][1] <= spans[i][0] and spans[i-1][3] <= spans[i][2],
                 'concurrent collectors or concurrent learners')
    # Same-child work is sequential. Only learner i and rollout i+1 can overlap.
    overlap = sum(max(0., min(spans[i-1][3], spans[i][1]) - max(spans[i-1][2], spans[i][0]))
                  for i in range(1, 2*rounds))
    rollout = sum(c-r for r, c, _, _ in spans.values())
    learning = sum(s-p for _, _, p, s in spans.values())
    times = dict(seconds=seconds, overlap_s=overlap, learning_s=learning, rollout_s=rollout,
                 outside_s=seconds+overlap-rollout-learning)
    _require(all(_equal(clock[k], t) for k, t in times.items()), 'phase totals')
    games = sum(r['games'] for r in runs.values())
    decisions = sum(r['decisions'] for r in runs.values())
    return dict(times, games=games, games_h=games*3600/seconds, voluntary_s=decisions/seconds)
