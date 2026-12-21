"""E1174. Measure the effect of routing on two overlapping training lanes.

Consume terminal archives after the ordinary training, audit and workload
checks. The clock is study['clock']. Count every accepted update once at
its saved gate. A child timer can overlap another child's timer.
"""
import json
from math import exp, fsum, isclose, isfinite, log
from statistics import fmean, stdev

import duplex_clock
import route_gate as gate
from stock_gate import require


SEEDS = ((1697, 1699), (1709, 1721))
COUNT = ('updates', 'games', 'decisions', 'replayed', 'disputed', 'rows', 'routed_rows',
         'route_checks', 'dense_captures', 'route_captures', 'timed')
ARENA = ('read_s', 'pack_s', 'inference_s', 'sample_record_s', 'overlap_work_s')
METRICS = ('games_h', 'voluntary_s', 'interior_games_h', 'interior_voluntary_s')
T975_DF3 = 3.182446305284263
NOTE = ('Post-warmup routing versus dense with both lanes sharing a GPU. Include all eight blocks, '
        'including repairs and cold captures. The interior diagnostic omits one round on each edge. '
        'Four adjacent periods average the two device log ratios before the descriptive paired t interval. '
        'CPU contention, overlap across boundaries and unequal rollout lengths can couple the devices. '
        'This estimates switching modes on this host. Simultaneous all-routed throughput remains untested. '
        'Training clocks exclude evaluation. Never sum overlapping learner timers to infer wall time.')


def _number(v):
    return type(v) in (int, float) and isfinite(v) and v >= 0


def _update(row, device, slot, i):
    proof, upload, log = row['route'], row['upload'], row['log']
    gate.verify(proof, device, i, False, slot=slot, log=log, upload=upload)
    audit, = [item for item in log if 'verified' in item]
    updates = [item for item in log if 'iteration' in item]
    passes = [item['ppo'] for item in log if 'ppo' in item]
    arena, timer = upload['arena'], log[-1]
    choices = log[-4]['decisions']
    require(proof['seed'] == SEEDS[device][slot] and len(updates) == 1 and len(passes) == 2
            and all(type(p['choices']) is int and p['choices'] == choices for p in passes)
            and type(choices) is int and choices > 0 and audit['streamed'] is True
            and audit['verified'] == arena['games'] == 432
            and arena['neural_steps'] == upload['primary']['rows']
            and arena['batches'] == upload['primary']['frames'], 'Incomplete accepted route update')
    one, two = timer['epochs_s']
    clocks = {k: timer[k] for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')}
    clocks.update(epoch1_s=one, epoch2_s=two)
    require(all(_number(t) for t in clocks.values()) and min(one, two) > 0 and _number(timer['total_s'])
            and isclose(fsum(clocks.values()), timer['total_s'], rel_tol=1e-12, abs_tol=1e-8),
            'Changed two-pass learner clock')
    clocks.update({k: audit[k] for k in ('native_s', 'recovery_s', 'audit_s')})
    clocks.update({k: arena[k] for k in ARENA}, arena_s=arena['seconds'])
    require(all(_number(v) for v in clocks.values()) and _number(row['segment']) and row['segment'] > 0
            and _number(row['wall_s']) and row['wall_s'] > 0, 'Missing or invalid primary timers')
    stats = proof['stats'] or {}
    return dict(updates=1, games=432, decisions=choices, replayed=len(audit['replayed']),
                disputed=len(audit['disputed']), rows=arena['neural_steps'], routed_rows=stats.get('rows', 0),
                route_checks=stats.get('checked', 0), dense_captures=proof['dense_captures'],
                route_captures=stats.get('captures', 0), timed=int(proof['timed']), learner_s=clocks,
                memory=proof['memory'])


def _totals(rows, seconds):
    counts = {k: sum(r[k] for r in rows) for k in COUNT}
    clocks = {k: fsum(r['learner_s'][k] for r in rows) for k in rows[0]['learner_s']}
    pace = dict(seconds=seconds, games_h=None, voluntary_s=None, seconds_per_432=None)
    if seconds is not None:
        require(_number(seconds) and seconds > 0, 'Invalid training duration')
        pace.update(games_h=counts['games']*3600/seconds, voluntary_s=counts['decisions']/seconds,
                    seconds_per_432=seconds/counts['updates'])
    # These are retained and peak allocator bytes for one actor process.
    # Overlapping lanes cannot be summed into a measured device peak.
    memory = [r['memory'] for r in rows]
    require(len({m['total'] for m in memory}) == 1, 'Changed actor device size')
    reserved = max(m['peak_reserved'] for m in memory)
    maxima = dict(total=memory[0]['total'], peak_reserved=reserved,
                  peak_allocated=max(m['peak_allocated'] for m in memory),
                  min_spare=int(.26*memory[0]['total'])-reserved)
    return dict(counts, **pace, learner_s=clocks, memory=maxima,
                learner_s_per_update={k: v/counts['updates'] for k, v in clocks.items()})


def _segments(markers):
    """queue_native carries forward each learner's own elapsed time.

    Compare only elapsed time since the current coordinator launch. The
    learners generally had different offsets at the same resume boundary.
    """
    segments = []
    for j, m in enumerate(markers):
        if not segments or segments[-1]['segment'] != m['segment']:
            segments.append(dict(segment=m['segment'], first=j, through_s=0., updates=0))
        start = m['route']['start']
        require(type(start) is int and 0 <= start <= j//2 and _number(m['wall_s']), 'Invalid route clock')
        offset = markers[2*(start-1) + j%2]['wall_s'] if start else 0.
        elapsed = m['wall_s'] - offset
        require(elapsed > segments[-1]['through_s'], 'Unordered route markers')
        segments[-1].update(through_s=elapsed, updates=segments[-1]['updates']+1)
    return segments


def score(files, clock, device):
    """Charge complete devices from launch through shutdown, including the cold prefix."""
    require(type(device) is int and device in (0, 1), 'Wrong route device')
    keys = [f'lane{j%2}/{j//2:04d}.ready.json' for j in range(80)]
    require({k for k in files if k.endswith('.ready.json')} == set(keys), 'Missing or extra route markers')
    markers = [json.loads(files[key]) for key in keys]
    rows = [_update(m, device, j%2, j//2) for j, m in enumerate(markers)]
    runs = {}
    for slot in range(2):
        lane = markers[slot::2]
        gate.verify_series([m['route'] for m in lane], device, slot)
        runs[f'lane{slot}'] = dict(segments=len({m['segment'] for m in lane}), updates=40, epochs=2,
                                    games=40*432, decisions=sum(r['decisions'] for r in rows[slot::2]),
                                    wall_s=lane[-1]['wall_s'])
    segments = _segments(markers)
    out = dict(device=device, job=gate.JOBS[device], segments=segments, blocks=None, warmup=None,
               totals=_totals(rows, None), reason='Restarted training or missing clock')
    if (len(segments) != 1 or any(m['route']['start'] for m in markers) or not clock
            or any(run['start_iteration'] for run in clock['runs'])):
        # The marker collection retains counts/timers for all segments. An
        # interrupted worker lacks a coordinator clock spanning its downtime.
        return out
    totals = duplex_clock.verify(clock, files, runs, rounds=40, early=True)
    saves = {e['index']: e['clock'] for child in clock['runs'] for e in child['events'] if e['event'] == 'saved'}
    require(set(saves) == set(range(80)) and all(saves[i] < saves[i+1] for i in range(79)),
            'Unordered coordinator saves')
    warmup = _totals(rows[:16], saves[15]-clock['start'])
    blocks = []
    for j in range(16, 80, 8):
        group = rows[j:j+8]
        active = gate.enabled(device, j//2)
        require(all(m['route']['enabled'] is active for m in markers[j:j+8]), 'Mixed route block')
        stamp = clock['unix_start']+(saves[j-1]-clock['start'])
        blocks.append(dict(_totals(group, saves[j+7]-saves[j-1]), start=j//2, enabled=active, unix_start=stamp,
                           interior_games=4*432, interior_decisions=sum(r['decisions'] for r in group[2:-2]),
                           interior_s=saves[j+5]-saves[j+1]))
    return dict(out, warmup=warmup, drain_s=clock['end']-saves[79], blocks=blocks,
                unix_start=clock['unix_start'], unix_end=clock['unix_end'],
                totals=_totals(rows, totals['seconds']), reason=None)


def _pairs(result):
    """Check all block boundaries and the independent ABBA/BAAB ordering."""
    rows = result['blocks']
    require(len(rows) == 8, 'Incomplete route crossover')
    previous = None
    pairs = []
    for b, row in enumerate(rows):
        active = (b in (1, 2, 4, 7)) != bool(result['device'])
        require(row['start'] == 8+4*b and row['enabled'] is active and row['updates'] == 8
                and row['games'] == 8*432 and row['interior_games'] == 4*432
                and 0 < row['interior_decisions'] < row['decisions'] and 0 < row['interior_s'] < row['seconds']
                and _number(row['unix_start']) and (previous is None or isclose(
                    previous, row['unix_start'], abs_tol=2e-6, rel_tol=0)), 'Interrupted or reassigned route block')
        previous = row['unix_start'] + row['seconds']
        if b % 2 == 0:
            pairs.append({})
        pairs[-1]['routed' if active else 'dense'] = row
    prefix, total = result['warmup'], result['totals']
    require(prefix['updates'] == 16 and all(prefix[k]+sum(row[k] for row in rows) == total[k] for k in COUNT)
            and isclose(prefix['seconds']+fsum(r['seconds'] for r in rows)+result['drain_s'], total['seconds'],
                        rel_tol=0, abs_tol=1e-6), 'Unaccounted route work or wall time')
    return pairs


def _rates(rows):
    data = _totals(rows, fsum(r['seconds'] for r in rows))
    inside = fsum(r['interior_s'] for r in rows)
    return dict(data, interior_games_h=3600*sum(r['interior_games'] for r in rows)/inside,
                interior_voluntary_s=sum(r['interior_decisions'] for r in rows)/inside)


def _summary(groups):
    cells = {key: _rates([period[key] for device in groups for period in device]) for key in ('dense', 'routed')}
    effects = {}
    for metric in METRICS:
        values = [fmean(log(_rates([p['routed']])[metric]/_rates([p['dense']])[metric]) for p in pair)
                  for pair in zip(*groups, strict=True)]
        mean = fmean(values)
        half = T975_DF3*stdev(values)/2
        effects[metric] = dict(ratio=exp(mean), paired95=[exp(mean-half), exp(mean+half)],
                               period_ratios=list(map(exp, values)),
                               pooled_ratio=cells['routed'][metric]/cells['dense'][metric])
    return dict(cells=cells, effects=effects)


def _concurrency(a, b):
    """Intersect steady save intervals in Unix time. Also align by the end anchors."""
    # Each device has a separate monotone process clock. An endpoint drift
    # is an alternative alignment, never extra training or a shorter run.
    drift = [r['unix_end']-r['unix_start']-r['totals']['seconds'] for r in (a, b)]
    require(all(abs(d) < .1 for d in drift), 'Inconsistent route wall anchors')

    def overlap(left, right):
        modes = dict(dense_dense=0., routed_routed=0., mixed=0.)
        same = 0.
        for x in a['blocks']:
            start = x['unix_start']+left
            for y in b['blocks']:
                other = y['unix_start']+right
                dt = max(0., min(start+x['seconds'], other+y['seconds']) - max(start, other))
                mode = 'mixed' if x['enabled'] != y['enabled'] else ('routed_routed' if x['enabled'] else 'dense_dense')
                modes[mode] += dt
                if x['start'] == y['start']:
                    same += dt
        total = fsum(modes.values())
        outside = []
        for r in (a, b):
            spans = r['blocks']
            require(isclose(spans[0]['unix_start'], r['unix_start']+r['warmup']['seconds'],
                            abs_tol=2e-6, rel_tol=0) and
                    isclose(spans[-1]['unix_start']+spans[-1]['seconds'],
                            r['unix_start']+r['totals']['seconds']-r['drain_s'], abs_tol=2e-6, rel_tol=0),
                    'Displaced route block anchors')
            outside.append(max(0., fsum(row['seconds'] for row in spans)-total))
        lo = max(a['blocks'][0]['unix_start']+left, b['blocks'][0]['unix_start']+right)
        hi = min(r['blocks'][-1]['unix_start']+r['blocks'][-1]['seconds']+shift
                 for r, shift in ((a, left), (b, right)))
        require(isclose(total, max(0., hi-lo), abs_tol=2e-5, rel_tol=0), 'Invalid overlap accounting')
        return dict(overlap_s=total, same_block_s=same, modes_s=modes, outside_peer_steady_s=outside,
                    mixed_fraction=modes['mixed']/total if total else None)

    return dict(start_difference_s=b['unix_start']-a['unix_start'], anchor_drift_s=drift,
                start_aligned=overlap(0., 0.), end_aligned=overlap(*drift))


def compare(a, b):
    """Pair adjacent changes on each device, clustering simultaneous host load."""
    require((a['device'], b['device']) == (0, 1) and (a['job'], b['job']) == gate.JOBS, 'Wrong route jobs')
    result = dict(eligible=False, fully_warm=False, reason=a['reason'] or b['reason'],
                  devices=None, pooled=None, concurrency=None, note=NOTE, totals=[a['totals'], b['totals']])
    if result['reason'] is not None:
        return result
    groups = [_pairs(a), _pairs(b)]
    warm = all(row['timed'] == 8 for r in (a, b) for row in r['blocks'])
    return dict(result, eligible=True, fully_warm=warm, devices=[_summary([g]) for g in groups],
                concurrency=_concurrency(a, b), pooled=_summary(groups), period_starts=[8, 16, 24, 32])
