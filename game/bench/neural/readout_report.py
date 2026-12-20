"""E593. Verify the complete ordered and packed actor comparison on the operator.

From game/ run python -IB bench/neural/readout_report.py ATTEMPT.
Only reads local evidence. Does not execute worker code, Torch or the simulator.
"""
import argparse
from hashlib import sha256
from heapq import heapreplace
from itertools import zip_longest
import json
import math
from pathlib import Path
from statistics import fmean
from struct import pack
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import integrated_activity
import queue_streams
import stream_fixture as fixture
from stream_fixture import require
from stream_results import RUNTIME


ARMS = ('ordered', 'packed')
# Independent E589 CPU counts, from actor_shapes.py on the four E428 tapes.
# upload = sum(2*n*(52 + 32*b + 36*a)). Last four fields count E591 slots
# and frames within graphable buckets only. Dynamic observations stay dense.
#           upload   dynamic rows   board slots   ordered slots   dense    computed   packed overflow
SHAPES = {
    'a0': (1844739456, 1634, 35419928, 35185536, 10466688, 1677184, 772, 3),
    'a1': (1845920168,  384, 35032256, 34988480, 10274496, 1626304, 835, 3),
    'b0': (1842706056,  433, 34907469, 34843296, 10238496, 1610016, 848, 3),
    'b1': (1855359792, 2189, 34975418, 34678400, 10243200, 1635456, 790, 3),
}


def _draws(choices, parallel):
    """Replay just the native dispatch order, refilling tied slots left to right."""
    slots = [[] for _ in range(parallel)]
    ends = [(0, i) for i in range(parallel)]
    for tape in choices:
        tick, i = ends[0]
        slots[i].extend(tape)
        heapreplace(ends, (tick+len(tape), i))
    h = sha256()
    for batch in zip_longest(*slots):
        moves = [v for v in batch if v is not None]
        h.update(pack(f'<{len(moves)}I', *moves))
    return h.hexdigest(), max(map(len, slots))


def _expected(tag):
    path, _, marker = fixture.tape(fixture.ARCHIVE, tag)
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    check = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    parallel = json.loads(path.read_bytes())['parallel']
    graphs, rollout = marker['log'][1:3]
    rows = sum(map(len, choices))
    answers, frames = _draws(choices, parallel)
    steps = sum(r['steps'] for r in check)
    require(parallel == 384 and rollout['games'] == len(choices) == len(check) == 432
            and rows == marker['log'][-1]['ordered_ppo']['observations']
            and rows + rollout['forced_passes'] == steps and frames == graphs['replays']+graphs['dynamic'],
            'Changed E428 draw schedule')
    upload, dynamic, slots, ordered, total, computed, packed, overflow = SHAPES[tag]
    return dict(audit=dict(games=432, complete=432, steps=steps, rows=rows, recovered=0,
                           unsupported=[], mismatched=[], regressions=[]),
                layout=dict(frames=frames, observations=rows, slots=slots, dynamic=dynamic,
                            ordered=rows-dynamic, ordered_slots=ordered, wide=0),
                evidence=dict(answers=answers, upload=upload, dynamic=graphs['dynamic']),
                coverage=dict(total=total, computed=computed, packed=packed, overflow=overflow),
                decisions=rollout['decisions'])


def _match(record, expected, reason):
    require(type(record) is dict and all(k in record and type(record[k]) is type(v) and record[k] == v
                                         for k, v in expected.items()), reason)


def _verify(data, tag, ref):
    require(data['tag'] == tag and data['gpu'] is True and data['simulator'] == queue_streams.SIM
            and (data['device'], data['torch'], data['cuda']) == RUNTIME
            and type(data['peak_bytes']) is int and 0 < data['peak_bytes'] < 24 << 30,
            'Wrong tape, device or runtime')
    proof = data['proof']
    audit, layout = proof['audit'], proof['layout']
    _match(audit, ref['audit'], 'Incomplete referee evidence')
    _match(layout, ref['layout'], 'Changed actor dispatch')
    _match(data['coverage'], ref['coverage'], 'Changed readout coverage')
    _match(data['evidence'], ref['evidence'], 'Changed archived draws or upload')
    require(Path(audit['workload']).name == tag+'-0000.json' and index.positive(audit['seconds'])
            and index.positive(layout['guard_s']) and index.positive(layout['peak']) and index.positive(layout['sends'])
            and data['frames'] == layout['frames'] and data['coverage'].keys() == ref['coverage'].keys()
            and index.sha256(data['evidence']['behavior']), 'Unexpected replay route or missing behavior')


def _measure(record, tag, slot, header, ticks):
    """Use only the guaranteed interior of the actor clock for GPU attribution."""
    data = record['trial']
    seconds, runs = data['seconds'], data['passes']
    require(len(seconds) == 5 and len(runs) == 10
            and all(len(row) == 2 and all(map(index.positive, row)) for row in seconds),
            'Expected one cold and four warm pairs')
    samples = {k: [] for k in ARMS}
    uid = header['devices'][slot]
    offset = record['unix_start']-header['start_unix']-record['start']
    previous = record['start']
    for i, row in enumerate(runs):
        pair, member = divmod(i, 2)
        arm = (slot+pair+member) % 2
        _match(row, dict(arm=arm, wall_s=seconds[pair][arm]), 'Wrong timing or counterbalance')
        _match(row['evidence'], data['evidence'], 'Changed behavior between actors or repeats')
        require(row['evidence'].keys() == data['evidence'].keys(), 'Unexpected evidence fields')
        left, right, wall = row['start'], row['end'], row['wall_s']
        require(index.positive(left) and index.positive(right) and previous <= left < right <= record['end']
                and wall <= right-left, 'Trial outside process or overlapping another pass')
        previous = right
        if pair:
            # A wall_s interval wholly inside [left,right] covers at least
            # [right-wall_s,left+wall_s]. Also exclude one second at each edge.
            inner = [t['gpu'][uid] for t in ticks if right-wall+offset+1 <= t['t'] < left+wall+offset-1]
            require(inner and all(index.positive(s['power_w']) and index.positive(s['memory_mib'])
                                  and 0 <= s['util_pct'] <= 100 for s in inner), 'Missing warm GPU samples')
            samples[ARMS[arm]].extend(inner)
    times = dict(zip(ARMS, map(sum, zip(*seconds[1:])), strict=True))
    require(index.positive(data['ratio'])
            and math.isclose(data['ratio'], times['ordered']/times['packed'], rel_tol=1e-12),
            'Ratio includes cold work or changed times')
    return dict(tag=tag, frames=data['frames'], dynamic=data['evidence']['dynamic'],
                cold_s=dict(zip(ARMS, seconds[0])), warm_s=times, ratio=data['ratio'],
                peak_bytes=data['peak_bytes'], behavior=data['evidence']['behavior'],
                answers=data['evidence']['answers'], coverage=data['coverage']), samples


def _summary(trials, samples):
    result = {}
    rows = sum(t['rows'] for t in trials)
    decisions = sum(t['decisions'] for t in trials)
    for arm in ARMS:
        seconds = sum(t['warm_s'][arm] for t in trials)
        group = samples[arm]
        result[arm] = dict(warm_s=seconds, rows_s=4*rows/seconds, decisions_s=4*decisions/seconds,
                           samples=len(group), activity_pct=fmean(s['util_pct'] for s in group),
                           watts=fmean(s['power_w'] for s in group),
                           peak_mib=max(s['memory_mib'] for s in group))
    ratio = result['ordered']['warm_s']/result['packed']['warm_s']
    coverage = {k: sum(t['coverage'][k] for t in trials) for k in ('total', 'computed', 'packed', 'overflow')}
    return dict(rows=rows, decisions=decisions, games=len(trials)*432, **result, ratio=ratio,
                frames=sum(t['frames'] for t in trials), dynamic=sum(t['dynamic'] for t in trials),
                graphable=coverage, reduction_pct=100*(1-1/ratio))


def analyze(records, header, ticks):
    require(set(records) == {0, 1} and all(type(k) is int for k in records), 'Require two devices')
    devices, trials = [], []
    pooled = {k: [] for k in ARMS}
    for slot, rows in sorted(records.items()):
        require(len(rows) == 2, 'Require both tapes on each device')
        samples = {k: [] for k in ARMS}
        tapes = []
        previous = previous_unix = 0.
        for i, row in enumerate(rows):
            tag = 'ab'[slot]+str(i)
            expected = _expected(tag)
            _verify(row['trial'], tag, expected)
            start, end, unix, stop = (row[k] for k in ('start', 'end', 'unix_start', 'unix_end'))
            require(type(row['slot']) is int and row['slot'] == slot
                    and all(map(index.positive, (start, end, unix, stop))) and previous <= start < end
                    and previous_unix <= unix < stop and abs((end-start)-(stop-unix)) < .5
                    and ticks[0]['t'] <= unix-header['start_unix'] and stop-header['start_unix'] <= ticks[-1]['t']+4,
                    'Wrong device, clock or deployment coverage')
            previous, previous_unix = end, stop
            measured, readings = _measure(row, tag, slot, header, ticks)
            measured.update(rows=expected['audit']['rows'], decisions=expected['decisions'])
            tapes.append(measured)
            for arm in ARMS:
                samples[arm].extend(readings[arm])
                pooled[arm].extend(readings[arm])
        devices.append(dict(slot=slot, tapes=tapes, combined=_summary(tapes, samples)))
        trials.extend(tapes)
    overlap = min(r[-1]['unix_end'] for r in records.values()) - max(r[0]['unix_start'] for r in records.values())
    require(overlap > 0, 'Missing concurrent campaigns')
    return dict(devices=devices, combined=_summary(trials, pooled), concurrent_span_s=overlap,
                note='Each tape counts once. Times sum four warm passes per actor, including packing and '
                     'readback. Ratios above one favor packing. GPU samples use interior warm windows. '
                     'Campaign overlap includes setup. Fixed replay omits simulation, sampling, verification, '
                     'credit, learning and saves. No additional training games.')


def report(attempt):
    import readout_plan as plan
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Wrong experiment')
    pins = plan.build(check=True)
    names = [j['name'] for j in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    records = {i: index.records(attempt, name, receipts[name]) for i, name in enumerate(names)}
    header, ticks = integrated_activity.read_trace(attempt, pins['launch'])
    return dict(pins=pins, archives=receipts, **analyze(records, header, ticks))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    print(json.dumps(report(p.parse_args().attempt), allow_nan=False))
