"""E606. Verify and time repeated two-pass PPO updates on the operator.

From game/ run python -IB bench/neural/union_report.py ATTEMPT.
No simulator, Torch, worker subprocess or GPU is needed for readback.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import integrated_activity
import queue_streams
import queue_union
import stream_fixture as fixture
from stream_fixture import require
from stream_results import RUNTIME, _actor, _expected, _same


SIZES = (0, 8, 16)
JOBS = ['union-606-a', 'union-606-b']
TIMING = {'unix_start', 'unix_end', 'layout_s', 'ppo_s'}
EVIDENCE = {'size', 'dense', 'projected', 'stores_sha256', 'ppo', 'coverage', 'checks',
            'shuffle', 'max_parameter_error'}


def _reference(tag):
    # This reads the authenticated E428 marker and all matching tapes.
    actor, update = _expected(fixture.ARCHIVE, tag)
    inputs = dict(rows=actor['rows'], decisions=actor['decisions'], games=432, verified=432)
    require(actor['games'] == 432 and len(update['ppo']) == 2
            and all(p['steps'] == inputs['rows'] and p['choices'] == inputs['decisions']
                    for p in update['ppo']), 'Invalid archived learner')
    return inputs, actor, update


def _number(value):
    return type(value) in (float, int) and math.isfinite(value)


def _work(row, size, ref):
    return _update(row, size, ref, EVIDENCE, size)


def _update(row, size, ref, fields, steps):
    """Check one dense or grouped update against the same E428 population."""
    require(type(row) is dict and row.keys() == TIMING | fields
            and type(row['size']) is int and row['size'] == size, 'Incomplete or misordered result')
    require(all(_same(row[key], ref[key]) for key in ('checks', 'shuffle', 'coverage') if key in fields),
            'Changed gather, optimizer, shuffle or coverage evidence')
    dense, projected, error = row['dense'], row['projected'], row['max_parameter_error']
    allocation = sum(p['board']+p['actions'] for p in ref['coverage']['passes'])
    require(type(dense) is type(projected) is int and dense == allocation and _number(error) and error >= 0
            and index.sha256(row['stores_sha256']), 'Invalid work or store evidence')
    if size == 0:
        require(projected == dense and error == 0 and _same(row['ppo'], ref['ppo'])
                and row['stores_sha256'] == ref['stores_sha256'], 'Dense update differs from E428')
    else:
        # A representative can serve at most one occurrence in each step.
        live = sum(p['padding'][k]['live'] for p in ref['ppo'] for k in ('board', 'actions'))
        require(0 < projected < dense and projected*steps >= live, 'Impossible projection count')
        require(type(row['ppo']) is list and len(row['ppo']) == 2, 'Expected both PPO passes')
        for actual, saved in zip(row['ppo'], ref['ppo'], strict=True):
            shape = ('steps', 'choices', 'padding')
            require(type(actual) is dict and actual.keys() == saved.keys()
                    and all(_same(actual[k], saved[k]) for k in shape)
                    and all(_number(actual[k]) for k in saved if k not in shape)
                    and 0 <= actual['clip_fraction'] <= 1 and actual['value_mse'] >= 0,
                    'Changed PPO work or invalid metric')
    return {key: row[key] for key in sorted(fields)}


def _device(row, slot, header, ticks, sizes, library, verify):
    tag = 'ab'[slot]+'0'
    inputs, actor, ref = _reference(tag)
    require(type(row) is dict and row.keys() == {'slot', 'start', 'end', 'unix_start', 'unix_end', 'trial'}
            and type(row['slot']) is int and row['slot'] == slot, 'Wrong device record')
    start, end, unix, stop = (row[k] for k in ('start', 'end', 'unix_start', 'unix_end'))
    epoch = header['start_unix']
    require(all(map(index.positive, (start, end, unix, stop))) and start < end and unix < stop
            and abs((end-start)-(stop-unix)) < .5
            and ticks[0]['t'] <= unix-epoch and stop-epoch <= ticks[-1]['t']+4,
            'Wrong process clock or monitoring coverage')
    trial = row['trial']
    require(type(trial) is dict and trial.keys() == {'tag', 'gpu', 'simulator', 'library', 'device',
            'torch', 'cuda', 'peak_bytes', 'input', 'results'} and trial['tag'] == tag
            and trial['gpu'] is True and (trial['device'], trial['torch'], trial['cuda']) == RUNTIME
            and trial['simulator'] == queue_streams.SIM and trial['library'] == library
            and type(trial['peak_bytes']) is int and 0 < trial['peak_bytes'] < 24 << 30
            and type(trial['input']) is dict and _same({k: trial['input'].get(k) for k in inputs}, inputs),
            'Wrong learner, tape, runtime or library')
    # Verify the full E470 warmup including the behavior and trajectory
    # digests. Its separate actor clock contributes nothing to PPO timings.
    source = {k: v for k, v in trial['input'].items() if k != 'verified'}
    _actor(source, (actor, ref))
    require(start <= source['start'] and source['end']+source['verification_s'] <= end,
            'Warmup outside the worker clock')
    order = sizes if slot == 0 else sizes[::-1]
    order = order + order[::-1] + order
    require(type(trial['results']) is list and len(trial['results']) == len(order),
            'Expected one cold and two warm sweeps')
    previous = unix
    proof, cold, warm = {}, {}, []
    uid = header['devices'][slot]
    for i, (run, size) in enumerate(zip(trial['results'], order, strict=True)):
        work = verify(run, size, ref)
        require(_same(proof.setdefault(size, work), work), 'Changed metrics, stores or layout within arm')
        left, right, layout, passes = (run[k] for k in ('unix_start', 'unix_end', 'layout_s', 'ppo_s'))
        require(all(map(index.positive, (left, right))) and previous <= left < right <= stop
                and type(passes) is list and len(passes) == 2 and all(map(index.positive, passes))
                and _number(layout) and (layout > 0 if size else layout == 0), 'Bad trial clock')
        wall = layout + sum(passes)
        require(abs(right-left-wall) < .25, 'Inconsistent layout and two-pass time')
        require(left-unix >= source['end']+source['verification_s']-start-.25, 'Warmup overlaps update')
        previous = right
        if i < len(sizes):
            cold[str(size)] = wall
            continue
        # Exclude both edges of the measured layout + PPO interval. Never
        # attribute setup, cold work or state hashing to any warm arm.
        samples = [t['gpu'][uid] for t in ticks if left-epoch+1 <= t['t'] < right-epoch-1]
        require(samples and all(index.positive(s['power_w']) and index.positive(s['memory_mib'])
                                and _number(s['util_pct']) and 0 <= s['util_pct'] <= 100 for s in samples),
                'Missing warm device readings')
        warm.append((size, layout, passes, samples))
    evidence = {str(size): {k: work[k] for k in ('stores_sha256', 'max_parameter_error', 'ppo',
                                                  'dense', 'projected')} for size, work in proof.items()}
    device = dict(slot=slot, tag=tag, peak_bytes=trial['peak_bytes'], cold_s=cold, input=inputs,
                  order=order, evidence=evidence)
    return device, warm


def _summary(devices, warm, sizes):
    """Each tape counts once. Pool times before dividing across GPU slots."""
    totals = {k: sum(d['input'][k] for d in devices) for k in ('games', 'rows', 'decisions')}
    arms = {}
    for size in sizes:
        runs = [r for r in warm if r[0] == size]
        require(len(runs) == 2*len(devices), 'Wrong warm count')
        samples = [reading for _, _, _, group in runs for reading in group]
        layout = sum(r[1] for r in runs)
        passes = [sum(r[2][i] for r in runs) for i in range(2)]
        seconds = layout+sum(passes)
        work = [d['evidence'][str(size)] for d in devices]
        dense, projected = (sum(p[k] for p in work) for k in ('dense', 'projected'))
        arms[str(size)] = dict(layout_s=layout, ppo_s=passes, warm_s=seconds,
                               per_repeat_s=[r[1]+sum(r[2]) for r in runs],
                               projected=projected, dense=dense, slot_reduction_pct=100*(1-projected/dense),
                               max_parameter_error=max(p['max_parameter_error'] for p in work),
                               samples=len(samples), activity_pct=fmean(s['util_pct'] for s in samples),
                               watts=fmean(s['power_w'] for s in samples),
                               peak_mib=max(s['memory_mib'] for s in samples))
    dense_s = arms['0']['warm_s']
    for arm in arms.values():
        arm.update(ratio=dense_s/arm['warm_s'], reduction_pct=100*(1-arm['warm_s']/dense_s))
    return dict(**totals, arms=arms)


def analyze(records, header, ticks, *, sizes=SIZES, library=queue_union.LIB_SHA, verify=_work):
    require(set(records) == {0, 1} and all(type(k) is int and type(v) is list and len(v) == 1
                                           for k, v in records.items()), 'Expected one report on each device')
    require(ticks and len(set(header['devices'])) == len(header['devices']) == 2, 'Wrong monitors')
    devices, pooled = [], []
    for slot, (row,) in sorted(records.items()):
        info, warm = _device(row, slot, header, ticks, sizes, library, verify)
        devices.append(dict(**info, combined=_summary([info], warm, sizes)))
        pooled.extend(warm)
    overlap = min(r[0]['unix_end'] for r in records.values())-max(r[0]['unix_start'] for r in records.values())
    require(overlap > 0, 'Missing concurrent campaigns')
    return dict(devices=devices, combined=_summary(devices, pooled, sizes), concurrent_span_s=overlap,
                note='Two warm repeats per arm and device, including layout and both PPO passes. '
                     'Ratios above one favor grouped reads. Counts cover each E428 tape once. '
                     'Activity samples use warm interiors. Fixed learner replay adds no training games.')


def report(attempt):
    import union_plan
    require(attempt.parent.resolve() == union_plan.TARGET.resolve(), 'Wrong experiment')
    pins = union_plan.build(check=True)
    require([job['name'] for job in union_plan.jobs()[0]] == JOBS, 'Wrong union jobs')
    archives = index.receipts(attempt/'campaign.log', attempt, pins['launch'], JOBS)
    records = {i: index.records(attempt, name, archives[name]) for i, name in enumerate(JOBS)}
    header, ticks = integrated_activity.read_trace(attempt, pins['launch'])
    return dict(pins=pins, archives=archives, **analyze(records, header, ticks))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False))
