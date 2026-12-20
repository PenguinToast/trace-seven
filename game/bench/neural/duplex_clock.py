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


def _commit(raw, start, previous, phases, wait, *, window=None):
    """Bound the native timer's unlogged start using the surrounding gates.

    StreamAudit opens after the timer starts. Resident enters after credit,
    and learning occurs inside staging. With early handoff use the verified
    stamp there instead of the earlier collector release. The marker is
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
    verified = collected
    if window is not None:
        reports = [r for r in marker['log'] if 'verified' in r]
        _require(len(reports) == 1 and reports[0]['verified'] == 432
                 and reports[0]['streamed'] is True, 'unverified early release')
        native = _number(reports[0]['native_s'])
        _require(wait < native <= timer['rollout_s'] + EPS, 'invalid primary duration')
        # Both the final Rust frame and the collector release precede
        # native's write of the choices, timed before any repair play.
        lower = max(lower, max(collected, window['primary_end']) - native)
        verified = window['verified']
    upper = min(rollout - wait, verified - first, commit - total)
    _require(lower <= upper + EPS, 'inconsistent learner and gate clocks')
    return wall


def _window(block):
    w = block[1]['early']
    _require(type(w) is dict and set(w) == {'released_at', 'tail_rows', 'tail_frames',
                                           'primary_end', 'verified'}, 'handoff fields')
    at, frames, rows = (w[k] for k in ('released_at', 'tail_frames', 'tail_rows'))
    _require(all(type(n) is int and n >= 0 for n in (at, frames, rows)), 'tail counts')
    release = block[1]['clock']
    primary, verified = _number(w['primary_end']), _number(w['verified'])
    if at:
        _require(at <= 32 and frames and at + frames - 1 <= rows <= at * frames
                 and release <= primary, 'invalid tail release')
    else:
        _require(frames == rows == 0 and primary <= release, 'invalid full primary release')
    _require(block[0]['clock'] < primary and max(primary, release) <= verified
             <= block[2]['clock'] - block[2]['wait_s'] + EPS, 'handoff timing')
    return w


def _handoff(spans, windows):
    """Keep released collector time distinct from the portion actually overlapped."""
    totals = dict(updates=len(windows), early=0, tail_frames=0, tail_rows=0,
                  remaining_s=0., tail_s=0., overlap_s=0., tail_overlap_s=0.)
    for i, w in windows.items():
        release = spans[i][1]
        totals['early'] += int(w['released_at'] > 0)
        totals['tail_frames'] += w['tail_frames']
        totals['tail_rows'] += w['tail_rows']
        totals['remaining_s'] += w['verified'] - release
        totals['tail_s'] += max(0., w['primary_end'] - release)
        if i+1 in windows:
            left, right = spans[i+1][0], windows[i+1]['primary_end']
            totals['overlap_s'] += max(0., min(right, w['verified']) - left)
            totals['tail_overlap_s'] += max(0., min(right, w['primary_end']) - left)
    return totals


def verify(clock, files, runs, *, rounds=ROUNDS, early=False):
    """Count both children's accepted work once over the coordinator's full wall."""
    start, end = _number(clock['start']), _number(clock['end'])
    seconds = end - start
    unix = _number(clock['unix_start'])
    _require(clock['mode'] == 'overlap' and len(clock['runs']) == 2
             and set(runs) == {'lane0', 'lane1'}, 'expected two GPU learners')
    _require(0 < start < end and 0 < unix < _number(clock['unix_end'])
             and abs(clock['unix_end'] - unix - seconds) < .1, 'inconsistent Unix anchors')
    _require(type(early) is bool, 'invalid early mode')
    spans, windows = {}, {}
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
                _require(('early' in event) == (early and phase == 'collected'), 'handoff mode')
                _require(type(reserved) is int and 0 < reserved <= MAX_RESERVED, 'GPU reservation')
                before = stamps[-1] if stamps else previous
                _require(before < stamp <= end and wait <= stamp-before+EPS
                         and (not wait or index and phase in ('rollout', 'learning')), 'gate time or wait')
                stamps.append(stamp)
            spans[index] = stamps
            if early:
                windows[index] = _window(block)
            wall = _commit(files[f'{lane}/{i:04d}.ready.json'], start, previous, stamps, block[0]['wait_s'],
                           window=windows.get(index))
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
    if early:
        times['handoff'] = _handoff(spans, windows)
    games = sum(r['games'] for r in runs.values())
    decisions = sum(r['decisions'] for r in runs.values())
    return dict(times, games=games, games_h=games*3600/seconds, voluntary_s=decisions/seconds)
