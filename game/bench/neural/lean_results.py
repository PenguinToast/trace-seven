"""Verify E532 ordered inference against both its control and the sealed E470 run."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_results as reference
import index_replicates as index
import integrated_activity as activity
import integrated_results as base
import lean_actor
import queue_lean as trial
from queue_integrated import require


def coverage(update, enabled):
    proof = update['timing']['lean_actor']
    routes = update['routes']
    require(routes['replayed'] == routes['disputed'] == [], 'expected original E470 games')
    if not enabled:
        require(proof is None, 'lean inference on control')
        return 0
    checked = lean_actor.verify(routes['ordered_actor'], proof)
    require(len(checked['leases']) == 1 and checked['refreshes'][0] == 1, 'missing fresh fast catalogue')
    return sum(checked['refreshes'])


def verify(slot, rows, cpu=False, tensors=None):
    order = trial.order(slot)
    require(len(rows) == 2 and order == (('lean', 'control') if slot else ('control', 'lean')),
            'incomplete lean comparison')
    settings = [base.expected(slot, lane, cpu) for lane in range(2)]
    metrics, matches, end = {}, {}, 0.
    for arm, raw in zip(order, rows, strict=True):
        require(raw['arm'] == arm and raw['clock']['unix_start'] >= end, 'wrong or overlapping arm')
        _, m = base.phase(slot, raw, 'submit' if cpu else 'both', settings, cpu)
        updates = [u for lane in raw['lanes'] for u in lane['updates']]
        m['refreshes'] = sum(coverage(u, arm == 'lean' and not cpu) for u in updates)
        if not cpu:
            m['guard_frames'] = m['actor_frames']
            reference.add_costs(m, raw['clock'], updates)
        metrics[arm], matches[arm] = m, reference.comparable(raw)
        end = raw['clock']['unix_end']
    historical = None if cpu else reference.baseline(slot, tensors if tensors is not None else base.references())
    differences = dict(within=base.differences(matches['control'], matches['lean']))
    if historical is not None:
        differences.update({arm: base.differences(historical, values) for arm, values in matches.items()})
    return dict(slot=slot, order=order, metrics=metrics, start=rows[0]['clock']['unix_start'], end=end,
                differences=differences, drift=any(differences.values()))


def summarize(devices):
    require([d['slot'] for d in devices] == [0, 1], 'missing lean GPU')
    overlap = min(d['end'] for d in devices) - max(d['start'] for d in devices)
    require(overlap > 0, 'disjoint devices')
    exact = all(set(d['differences']) == {'within', 'control', 'lean'}
                and not any(d['differences'].values()) for d in devices)
    comparisons = {}
    if exact:
        for key in ('seconds', 'native_s', 'rollout_s', 'learning_s', 'ppo_s'):
            old, new = ([d['metrics'][arm][key] for d in devices] for arm in ('control', 'lean'))
            require(all(base.positive(x) for x in old+new), 'missing phase timing')
            comparisons[key] = dict(ratio=sum(old)/sum(new), by_gpu=[x/y for x, y in zip(old, new)])
    return dict(devices=devices, exact=exact, comparisons=comparisons, concurrent_span_s=overlap,
                note='Ratios divide control seconds by lean seconds. Device wall includes both learners, '
                     'graph capture, independent audits, two passes and saves. These games repeat E470.')


def report(attempt):
    import lean_plan as plan
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'wrong lean study')
    pins = plan.build(check=True)
    names = [job['name'] for job in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    tensors = base.references()
    trace = activity.read_trace(attempt, pins['launch'])
    intervals, results = [[], []], []
    for slot, name in enumerate(names):
        rows = index.records(attempt, name, receipts[name])
        result = verify(slot, rows, tensors=tensors)
        for arm, raw in zip(result['order'], rows, strict=True):
            clock = raw['clock']
            start = clock['unix_start'] - trace[0]['start_unix']
            intervals[slot].append((arm, start, start+clock['seconds']))
            metrics = result['metrics'][arm]
            usage = activity.device_phase(*trace, slot, raw, metrics)
            metrics.update(active=usage['active'], sampled_peak_mib=usage['peak_mib'])
        results.append(dict(name=name, archive=receipts[name], **result))
    return dict(pins=pins, common=activity.common(*trace, intervals), **summarize(results))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False, indent=2))
