"""E379 timing for one device. Compare the same updates and panel under two schedules.

The caller separately checks the actual checkpoint, audit and panel proofs.
Only the coordinator clock is a throughput denominator. Updates are timed
inside the training process and cannot be added to its elapsed time.
"""
from math import fsum, isclose, isfinite


_PHASES = ('rollout_s', 'credit_s', 'staging_s', 'ppo_s', 'save_s')


def _require(ok, message):
    if not ok:
        raise ValueError('Panel overlap clock: ' + message)


def _number(value):
    _require(type(value) in (int, float) and isfinite(value) and value >= 0, 'invalid timestamp or duration')
    return value


def _span(pair, bounds=None):
    _require(isinstance(pair, (list, tuple)) and len(pair) == 2, 'expected two timestamps')
    start, end = map(_number, pair)
    _require(start < end and (bounds is None or bounds[0] <= start < end <= bounds[1]),
             'empty or out-of-window interval')
    return start, end


def _common(x, y):
    return max(0., min(x[1], y[1]) - max(x[0], y[0]))


def _run(row, mode, smoke):
    _require(isinstance(row, dict) and row.get('mode') == mode, 'wrong schedule')
    wall = _span((row.get('start'), row.get('end')))
    unix = _span((row.get('unix_start'), row.get('unix_end')))
    seconds = wall[1] - wall[0]
    _require(unix[0] > 0 and abs(unix[1] - unix[0] - seconds) < .1, 'inconsistent Unix clock')
    train = _span(row.get('train'), wall)
    panel = _span(row.get('panel'), wall)
    training_s, panel_s = train[1] - train[0], panel[1] - panel[0]
    measured = _number(row.get('panel_seconds'))
    _require(0 < measured <= panel_s + 1e-6, 'panel timer exceeds its window')
    count, size = (2, 2) if smoke else (4, 432)
    updates = row.get('updates')
    _require(isinstance(updates, list) and len(updates) == count, 'wrong number of updates')
    previous = train[0]
    spans, population = [], []
    for i, update in enumerate(updates):
        _require(isinstance(update, dict) and type(update.get('i')) is int and update['i'] == i,
                 'missing or reordered update')
        span = _span((update.get('start'), update.get('end')), train)
        _require(previous <= span[0], 'overlapping updates')
        previous = span[1]
        _require(type(update.get('games')) is int and update['games'] == size
                 and type(update.get('decisions')) is int and update['decisions'] > 0, 'invalid population')
        times = [_number(update.get(k)) for k in _PHASES]
        _require(min(times) > 0 and isclose(fsum(times), span[1]-span[0], rel_tol=1e-12, abs_tol=1e-6),
                 'inconsistent update timers')
        spans.append(span)
        population.append(update['decisions'])

    overlap = _common(train, panel)
    update_overlap = fsum(_common(t, panel) for t in spans)
    if mode == 'serial':
        _require(panel[1] <= train[0], 'serial panel must finish before training')
    else:
        _require(update_overlap > 0, 'panel missed all updates')
    union = training_s + panel_s - overlap
    phases = {k: fsum(u[k] for u in updates) for k in _PHASES}
    games, decisions = count * size, sum(population)
    # panel_seconds has no exact start anchor. Its unmeasured subprocess
    # overhead could all fall inside the overlap with actual updates.
    result = dict(seconds=seconds, games=games, decisions=decisions, training_s=training_s,
                  panel_s=panel_s, panel_seconds=measured, overlap_s=overlap,
                  union_s=union, outside_s=max(0., seconds-union),
                  update_s=fsum(b-a for a, b in spans), update_overlap_s=update_overlap,
                  panel_overlap_floor_s=max(0., update_overlap-max(0., panel_s-measured)),
                  games_h=games*3600/seconds, voluntary_s=decisions/seconds, **phases)
    return result, population


def measure(runs, order, *, smoke=False):
    """Validate one counterbalanced pair. games_h includes the entire panel."""
    _require(type(smoke) is bool and isinstance(runs, (list, tuple)) and len(runs) == 2
             and isinstance(order, (list, tuple)) and tuple(order) in
             (('serial', 'overlap'), ('overlap', 'serial')), 'expected one run of each mode')
    modes, counts = {}, {}
    for row, mode in zip(runs, order, strict=True):
        modes[mode], counts[mode] = _run(row, mode, smoke)
    first, second = runs
    gap = second['start'] - first['end']
    unix_gap = second['unix_start'] - first['unix_end']
    _require(gap >= 0 and unix_gap >= 0 and abs(gap-unix_gap) < .1, 'interleaved or inconsistent runs')
    _require(counts['serial'] == counts['overlap'], 'mismatched decisions per update')
    return dict(speedup=modes['serial']['seconds']/modes['overlap']['seconds'], modes=modes)
