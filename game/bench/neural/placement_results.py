"""E1056. Verify paired learning gains and isolate intervals with both devices in the same CPU condition.

Run placement_results.py ATTEMPT from operator game/. Use only complete
blocks with matching positions in each adjacent pair for the timing estimate.
All games still count toward training, repairs and the full training clock.
"""
import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from forecast_results import Study
import placement_gate as gate
import placement_plan as plan
import queue_placement as worker
from span_window import _bind
import tempo_results as paired


def protocol():
    require(all(re.fullmatch('[0-9a-f]{64}', key or '') for key in (plan.PLAN, plan.LAUNCH))
            and plan.TARGET.name == 'cloud-placement-e1056' and (plan.ROUNDS, plan.MID) == (40, 16)
            and paired.plan.ROUNDS == plan.ROUNDS
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('placement-a', 'placement-b')
            and plan.TREATMENT == {'placement-a': 1, 'placement-b': 0}
            and plan.SEEDS == {'placement-a': (1583, 1583), 'placement-b': (1597, 1597)}
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[k+'-0'] == plan.WORKLOADS[k+'-1'] for k in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2, 'Changed E1056 pair')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40, seeds=plan.SEEDS,
                 arms={k: {} for k in plan.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def timeline(files, slot):
    """Read only after duplex_clock, independent TS receipts and all placement markers passed."""
    study = json.loads(files['study.json'])
    if study['resumed']:
        return None
    work = {}
    layout = None
    for lane in study['clock']['runs']:
        events = lane['events']
        for i in range(40):
            j = i*2 + lane['slot']
            proof = json.loads(files[f"lane{lane['slot']}/{i:04d}.ready.json"])
            mask = proof['placement']
            gate.verify(mask, slot, i, False)
            layout = layout or mask['layout']
            rollout, collected, learning, saved = [e['clock'] for e in events[4*i:4*i+4]]
            choices = proof['log'][-4]['decisions']
            require(mask['layout'] == layout and rollout <= mask['start'] <= mask['ready'] < collected
                    < learning < mask['end'] <= saved and type(choices) is int and choices > 0,
                    'Placement outside the authenticated rollout and update')
            work[j] = dict(start=mask['start'], ready=mask['ready'], saved=saved, rollout=rollout,
                           choices=choices)
    rows = [work[i] for i in range(80)]
    require(all(r['saved'] < s['saved'] for r, s in zip(rows, rows[1:])), 'Out of order saves')
    return dict(layout=layout, rows=rows)


def eligible(streams, b, device=None):
    """Exclude switches and long tails, even if the nominal round labels match."""
    first = 16 + 8*b
    # Both learners per device must already have acquired the requested
    # mask. Stop as soon as either device could start changing it again.
    left = max(s[first+k]['ready'] for s in streams for k in (0, 1))
    right = min(s[first+8]['start'] if first+8 < len(s) else s[-1]['saved'] for s in streams)
    samples = streams if device is None else (streams[device],)
    return {offset for offset in range(1, 8)
            if all(left <= min(s[first+offset-1]['saved'], s[first+offset]['rollout'])
                   and s[first+offset]['saved'] <= right for s in samples)}


def rate(rows, indices):
    seconds = sum(rows[j]['saved']-rows[j-1]['saved'] for j in indices)
    choices = sum(rows[j]['choices'] for j in indices)
    require(seconds > 0 and choices > 0, 'Empty or unordered placement span')
    return dict(games_h=432*len(indices)*3600/seconds, decisions_s=choices/seconds,
                seconds=seconds, decisions=choices, games=432*len(indices))


def per_device(streams):
    """Sensitivity only. Keep real-time overlap on both devices and
    match the position across conditions on each device separately.
    Unequal sample counts preclude a joint elapsed-time estimate.
    """
    results = []
    for device, rows in enumerate(streams):
        offsets = []
        selected = {'free': [], 'split': []}
        for first in range(0, 8, 2):
            common = sorted(eligible(streams, first, device) & eligible(streams, first+1, device))
            offsets.append(common)
            for block in (first, first+1):
                arm = 'free' if gate.ORDER[block] is None else 'split'
                selected[arm].extend(16+8*block+k for k in common)
        results.append(dict(device=device, offsets=offsets, matched_updates=len(selected['free'])))
        if all(offsets):
            results[-1]['estimate'] = {arm: rate(rows, indices) for arm, indices in selected.items()}
        else:
            results[-1].update(estimate=None, reason='incomplete paired overlap')
    return results


def aggregate(streams, indices):
    devices = [rate(rows, indices) for rows in streams]
    return dict(devices=devices, slow_s=max(d['seconds'] for d in devices),
                pooled_decisions_s=sum(d['decisions'] for d in devices)/sum(d['seconds'] for d in devices),
                pooled_games_h=2*432*len(indices)*3600/sum(d['seconds'] for d in devices))


def compare(clocks):
    require(len(clocks) == 2, 'Expected both devices')
    if None in clocks:
        return dict(estimate=None, reason='restarted')
    require(clocks[0]['layout'] == clocks[1]['layout'], 'Different CPU topologies')
    streams = [c['rows'] for c in clocks]
    require(all(len(s) == 80 for s in streams), 'Incomplete placement schedule')
    selected = {'free': [], 'split': []}
    pairs = []
    for b in range(0, 8, 2):
        offsets = sorted(eligible(streams, b) & eligible(streams, b+1))
        record = dict(first_round=8+4*b, offsets=offsets)
        for block in (b, b+1):
            arm = 'free' if gate.ORDER[block] is None else 'split'
            indices = [16+8*block+offset for offset in offsets]
            if offsets:
                record[arm] = aggregate(streams, indices)
                selected[arm].extend(indices)
        pairs.append(record)
    result = dict(layout=clocks[0]['layout'], pairs=pairs, estimate=None,
                  per_device_sensitivity=per_device(streams),
                  matched_updates_per_device=len(selected['split']))
    if all(p['offsets'] for p in pairs):
        result['estimate'] = {arm: aggregate(streams, indices) for arm, indices in selected.items()}
    else:
        result['reason'] = 'incomplete paired overlap'
    return result


training = _bind(paired.training, plan=plan)
_strength = _bind(paired.detail, worker=worker, plan=plan, training=training)
_summary = _bind(paired.summarize, plan=plan)


def detail(files, panels, *, slot, course):
    result = _strength(files, panels, slot=slot, course=course)
    result['placement'] = timeline(files, slot)
    return result


def summarize(devices, parents):
    result = _summary(devices, parents)
    result['placement'] = compare([d['detail'].pop('placement') for d in devices])
    return result


report = _bind(paired.report, protocol=protocol, plan=plan, detail=detail, summarize=summarize)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    args = cli.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
