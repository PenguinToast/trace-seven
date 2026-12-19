"""E546 timing for two uninterrupted, counterbalanced Scratch training jobs.

Call after curve_results.timing and verification of the mode on each update.
Each period has five updates per learner. Charge each completion the elapsed
time since the preceding saved gate. Charge startup to the first completion
and shutdown to the last. These full periods partition the training clock.

For indices k..k+9, measure the interior from saved[k+1] to saved[k+7].
The first rollout on each learner (including its initial graph captures)
has finished before the left gate. The next mode cannot start before
saved[k+8]. Drop two completions at each end even when the mode repeats,
leaving three per learner. Later unseen graph shapes can still require
capture. These are throughput windows, not individual update latencies
or independent replications.
"""
import math


ORDER = ('stock', 'combo', 'combo', 'stock', 'combo', 'stock', 'stock', 'combo')
ROUNDS = 40
GAMES = 432
PERIOD = 10
TRIM = 2
PHASES = ('rollout', 'collected', 'learning', 'saved')


def _require(ok, reason):
    if not ok:
        raise ValueError('Invalid switch clock: ' + reason)


def _stamp(t):
    _require(type(t) in (int, float) and math.isfinite(t) and t > 0, 'invalid timestamp')
    return t


def _read(study, supplied):
    clock = study['clock']
    start, end = _stamp(clock['start']), _stamp(clock['end'])
    elapsed = end - start
    _require(study['resumed'] is False and clock['mode'] == 'overlap' and len(clock['runs']) == 2
             and elapsed > 0 and abs(_stamp(clock['unix_end']) - _stamp(clock['unix_start']) - elapsed) < .1,
             'expected uninterrupted duplex training')
    gates, counts = {}, {}
    if supplied is not None:
        _require(len(supplied) == 2, 'wrong number of decision series')
    for slot, run in enumerate(clock['runs']):
        stats = study['performance'][f'lane{slot}']
        epochs = stats['epoch2']
        _require((run['slot'], run['start_iteration'], run['end_iteration']) == (slot, 0, ROUNDS)
                 and stats['timing_segments'] == 1 and stats['games'] == ROUNDS*GAMES
                 and len(run['events']) == 4*ROUNDS and len(epochs) == ROUNDS, 'incomplete learner')
        decisions = [e['choices'] for e in epochs]
        _require([e['iteration'] for e in epochs] == list(range(ROUNDS))
                 and all(type(n) is int and n > 0 for n in decisions) and sum(decisions) == stats['decisions']
                 and (supplied is None or decisions == list(supplied[slot])), 'changed voluntary decisions')
        previous = start
        for i, count in enumerate(decisions):
            index = 2*i + slot
            events = run['events'][4*i:4*i+4]
            _require(all(type(e['index']) is int and e['index'] == index and e['event'] == phase
                         for e, phase in zip(events, PHASES, strict=True)), 'wrong gate order')
            r, c, l, s = gates[index] = tuple(_stamp(e['clock']) for e in events)
            _require(previous < r < c < l < s <= end, 'invalid learner chronology')
            previous = s
            counts[index] = count

    rows, active = [], []
    overlap = rollout = learning = 0.
    for i in range(2*ROUNDS):
        r, c, l, s = gates[i]
        if i:
            _, last_c, last_l, last_s = gates[i-1]
            _require(last_c <= r and last_s <= l, 'concurrent collectors or learners')
            overlap += max(0., min(last_s, c) - max(last_l, r))
        rollout += c-r
        learning += s-l
        active.extend(((r, c), (l, s)))
        left = gates[i-1][-1] if i else start
        right = s if i+1 < 2*ROUNDS else end
        rows.append(dict(left=left, right=right, decisions=counts[i], rollout_s=c-r, learning_s=s-l))
    totals = dict(seconds=elapsed, overlap_s=overlap, rollout_s=rollout, learning_s=learning,
                  outside_s=elapsed+overlap-rollout-learning)
    _require(all(math.isclose(clock[k], t, abs_tol=1e-5) for k, t in totals.items()), 'changed phase totals')
    # Union the two kinds of gate before intersecting the two devices.
    merged = []
    for a, b in sorted(active):
        if merged and a <= merged[-1][1]:
            merged[-1] = merged[-1][0], max(merged[-1][1], b)
        else:
            merged.append((a, b))
    return rows, merged


def _stats(rows):
    seconds = sum(r['right']-r['left'] for r in rows)
    decisions = sum(r['decisions'] for r in rows)
    games = len(rows)*GAMES
    # The two component durations can overlap and cross a saved-gate boundary.
    return dict(updates=len(rows), games=games, decisions=decisions, seconds=seconds,
                games_h=3600*games/seconds, voluntary_s=decisions/seconds,
                rollout_s=sum(r['rollout_s'] for r in rows), learning_s=sum(r['learning_s'] for r in rows))


def _summary(periods):
    result = {}
    for label, select in (('interior', lambda p: p[TRIM:-TRIM]), ('edges', lambda p: p[:TRIM]+p[-TRIM:]),
                          ('full', lambda p: p)):
        arms = {arm: _stats([row for mode, p in periods if mode == arm for row in select(p)])
                for arm in ('stock', 'combo')}
        arms['combo_over_stock'] = {k: arms['combo'][k]/arms['stock'][k] for k in ('games_h', 'voluntary_s')}
        result[label] = arms
    return result


def _simultaneous(active, periods):
    """Active collector or learner gates on both GPUs, within corresponding interiors."""
    intervals = [(p[TRIM]['left'], p[-TRIM-1]['right']) for p in periods]
    left = max(a for a, b in intervals)
    right = min(b for a, b in intervals)
    shared = sum(max(0., min(b, d, right)-max(a, c, left))
                 for a, b in active[0] if a < right and b > left
                 for c, d in active[1] if c < right and d > left)
    _require(shared > 0, 'no simultaneous training in matched period interiors')
    return dict(shared_active_s=shared, shared_wall_s=right-left,
                share_of_interior=[shared/(b-a) for a, b in intervals])


def compare(studies, decisions=None):
    """Studies in GPU order. Optionally cross-check [GPU][lane][update] voluntary counts.

    Pooled seconds are GPU-seconds, so pooled rates are per GPU. Never divide
    whole updates by only the portion of time shared with the other device.
    """
    _require(len(studies) == 2 and (decisions is None or len(decisions) == 2), 'expected both GPUs')
    active, devices, all_periods = [], [], []
    for gpu, study in enumerate(studies):
        rows, windows = _read(study, None if decisions is None else decisions[gpu])
        active.append(windows)
        order = ORDER if gpu == 0 else tuple('stock' if mode == 'combo' else 'combo' for mode in ORDER)
        periods = [(mode, rows[i*PERIOD:(i+1)*PERIOD]) for i, mode in enumerate(order)]
        all_periods.append(periods)
        details = [dict(mode=mode, first_s=p[0]['right']-p[0]['left'], last_s=p[-1]['right']-p[-1]['left'],
                        leading_s=p[TRIM]['left']-p[0]['left'], trailing_s=p[-1]['right']-p[-TRIM-1]['right'],
                        full=_stats(p), interior=_stats(p[TRIM:-TRIM])) for mode, p in periods]
        devices.append(dict(slot=gpu, training=_stats(rows), periods=details, **_summary(periods)))
    # Both coordinators use time.monotonic() on this one host.
    offsets = [s['clock']['unix_start']-s['clock']['start'] for s in studies]
    _require(abs(offsets[0]-offsets[1]) < .1, 'inconsistent host clock anchors')
    simultaneous = [_simultaneous(active, (a, b)) for (_, a), (_, b) in zip(*all_periods, strict=True)]
    return dict(devices=devices, simultaneous=simultaneous, pooled=_summary(all_periods[0]+all_periods[1]))
