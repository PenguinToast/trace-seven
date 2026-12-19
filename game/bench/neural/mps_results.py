"""E520. Verify both private scheduling arms on the original E470 training trajectories.

From game/ run python -IB bench/neural/mps_results.py ATTEMPT.
Require a complete device sample log and exact process membership in both arms.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_results as shared
import index_replicates as index
import integrated_activity as activity
import integrated_results as base
import mps_session
import queue_mps as trial
from queue_integrated import require


ARMS = ('ordinary', 'mps')
CLOCKS = ('session_s', 'seconds', 'native_s', 'rollout_s', 'learning_s', 'ppo_s')


def membership(slot, rows, cpu, uuid):
    order = trial.order(slot)
    require(order == (ARMS[::-1] if slot else ARMS) and len(rows) == 2, 'incomplete comparison')
    previous, devices = 0., []
    for arm, row in zip(order, rows, strict=True):
        timing, clock = row['session'], row['clock']
        require(row['scheduling'] == arm and set(timing) == {'start', 'end', 'seconds', 'proof'}
                and all(base.positive(timing[k]) for k in ('start', 'end', 'seconds'))
                and previous <= timing['start'] <= clock['unix_start'] < clock['unix_end'] <= timing['end']
                and abs(timing['end']-timing['start']-timing['seconds']) < .1
                and timing['seconds'] >= clock['seconds'], 'wrong arm or session timing')
        previous = timing['end']
        if cpu:
            require(timing['proof'] is None and uuid is None, 'unexpected CPU process proof')
        else:
            require(uuid is not None, 'missing measured GPU')
            proof = mps_session.verify(timing['proof'], arm == 'mps', uuid)
            device = proof['children'][0]
            devices.append((device['driver'], device['sms']))
    require(cpu or devices[0] == devices[1], 'changed CUDA devices or provisioned capacity')
    return order


def verify(slot, rows, cpu=False, tensors=None, uuid=None):
    order = membership(slot, rows, cpu, uuid)
    settings = [base.expected(slot, lane, cpu) for lane in range(2)]
    metrics, matches = {}, {}
    for arm, raw in zip(order, rows, strict=True):
        _, m = base.phase(slot, raw, 'submit' if cpu else 'both', settings, cpu)
        updates = [u for lane in raw['lanes'] for u in lane['updates']]
        require(all(u['routes']['replayed'] == u['routes']['disputed'] == [] for u in updates),
                'MPS comparison requires no repairs')
        if not cpu:
            m['guard_frames'] = m['actor_frames']
            shared.add_costs(m, raw['clock'], updates)
            m.update(session_s=raw['session']['seconds'], process=raw['session']['proof'])
        metrics[arm] = m
        matches[arm] = shared.comparable(raw)
    ref = None if cpu else shared.baseline(slot, tensors if tensors is not None else base.references())
    return dict(slot=slot, order=order, metrics=metrics, start=rows[0]['session']['start'],
                end=rows[-1]['session']['end'], drift=base.differences(matches['ordinary'], matches['mps']),
                vs_e470={arm: base.differences(ref, matches[arm]) for arm in ARMS} if ref is not None else {})


def summarize(devices, common):
    require([d['slot'] for d in devices] == [0, 1], 'missing GPU')
    # A gap between the two sessions can contain the other GPU's entire
    # benchmark. Only intersect actual child clocks with the telemetry.
    require(all(any(row['arms'] == list(order) and base.positive(row['seconds']) and row['samples'] > 0
                    for row in common) for order in (ARMS, ARMS[::-1])),
            'missing sampled training overlap in one or both orders')
    overlap = sum(row['seconds'] for row in common)
    # membership() already matched each arm to the corresponding sampler ID
    # and checked both child contexts. UUID case must not create a second GPU.
    gpu = [d['metrics']['ordinary']['process']['children'][0] for d in devices]
    require(len({row['uuid'].lower() for row in gpu}) == 2
            and len({(row['driver'], row['sms']) for row in gpu}) == 1,
            'expected distinct GPUs with matching driver and SM count')
    exact = all(d['drift'] == [] and d['vs_e470'] == {a: [] for a in ARMS} for d in devices)
    comparisons = {}
    for key in CLOCKS:
        old, new = ([d['metrics'][arm][key] for d in devices] for arm in ARMS)
        require(all(base.positive(t) for t in old + new), 'missing timing')
        comparisons[key] = dict(ratio=sum(old)/sum(new) if exact else None,
                                by_gpu=[a/b for a, b in zip(old, new, strict=True)] if exact else None)
    return dict(devices=devices, exact=exact, comparisons=comparisons, concurrent_span_s=overlap,
                note='Ratios divide ordinary by private MPS seconds. Session includes daemon setup and shutdown. '
                     'Training includes launch, independent audit, both PPO passes and saves. '
                     'Concurrent seconds count only overlapping training clocks. Both opposite orders '
                     'require telemetry during overlap. No strength claim or policy promotion.')


def report(attempt):
    import mps_plan as plan

    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'wrong MPS directory')
    pins = plan.build(check=True)
    names = [j['name'] for j in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    tensors = base.references()
    header, ticks = activity.read_trace(attempt, pins['launch'])
    intervals = [[], []]
    results = []
    for slot, name in enumerate(names):
        rows = index.records(attempt, name, receipts[name])
        result = verify(slot, rows, tensors=tensors, uuid=header['devices'][slot])
        for arm, raw in zip(result['order'], rows, strict=True):
            clock = raw['clock']
            start = clock['unix_start'] - header['start_unix']
            intervals[slot].append((arm, start, start+clock['seconds']))
            metrics = result['metrics'][arm]
            load = activity.device_phase(header, ticks, slot, raw, metrics)
            metrics.update(active=load['active'], sampled_peak_mib=load['peak_mib'])
        results.append(dict(name=name, archive=receipts[name], **result))
    common = activity.common(header, ticks, intervals)
    return dict(pins=pins, common=common, **summarize(results, common))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False, indent=2))
