"""Check the E505 fused gather against ordinary routing and E470 on both GPUs.

From game/ run python -IB bench/neural/gather_results.py ATTEMPT.
Use the sealed reports and local reference digests only.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_results as guard
import integrated_results as base
from queue_integrated import require
from queue_join import DEAL, TAPE


ARMS = ('ordinary', 'fused')
CLOCKS = ('seconds', 'learning_s', 'ppo_s')


def check_pass(counts, expected, fallback, cpu):
    """High fan-in changes only link delivery. Wide boards bypass fusion."""
    require(fallback in ('none', 'links', 'dense') and type(cpu) is bool
            and expected['forward'] == expected['backward'] > 0 and expected['board'] > 0,
            'invalid gather route')
    n = 0 if fallback == 'dense' else expected['forward']
    require(type(counts) is dict and all(type(x) is int for x in counts.values())
            and counts == dict(forward=n, backward=n, board=expected['board'] if n else 0,
                               cpu=n if cpu else 0, cuda=0 if cpu else n),
            'incomplete gather coverage')


def preflight(slot, row, cpu):
    device = 'cpu' if cpu else 'cuda'
    require(row['slot'] == slot and row['device'] == device and row['precision'] == 'high'
            and row['simulator'] == (base.trial.WINDOWS if cpu else base.trial.SIM)
            and (row['tape'], row['deal'], row['verified_rows']) == (TAPE, DEAL, 186939)
            and len(row['checks']) == 2, 'missing gather preflight')
    proof = row.get('proof')
    require(proof == dict(device=device, exact=True, cases=6, board=2*(3 + 5*113 + 32*256), fp32=3, bf16=3)
            and proof['exact'] is True, 'missing gather self-test')
    one = dict(forward=1, backward=1, board=99200, actions=14720)
    for item, amp in zip(row['checks'], (True, False), strict=True):
        require(item['bf16'] is amp and item['compared'] == 1031 and item['coverage'] == dict(
            observations=631, fallback='links', peaks=[30, 32], maxima=[155, 23], passes=[one, one]),
            'incomplete high fan-in gradient check')
        check_pass(item['counts'], {k: 2*v for k, v in one.items()}, 'links', cpu)


def dispatch(update, arm, cpu):
    route = update['timing'].get('gather_sum')
    enabled = arm == 'fused'
    require(arm in ARMS and type(route) is dict and route.keys() == {'enabled', 'passes'}
            and route['enabled'] is enabled and type(route['passes']) is list
            and len(route['passes']) == (2 if enabled else 0), 'wrong gather arm or pass count')
    if not enabled:
        return 0
    ordered = update['routes']['ordered_ppo']
    for counts, expected in zip(route['passes'], ordered['passes'], strict=True):
        check_pass(counts, expected, ordered['fallback'], cpu)
    return sum(p['forward'] for p in route['passes'])


def verify(slot, rows, cpu=False, tensors=None):
    require(type(slot) is int and slot in (0, 1) and len(rows) == 3, 'missing preflight or gather arm')
    preflight(slot, rows[0], cpu)
    order = ARMS[::-1] if slot else ARMS
    settings = [base.expected(slot, lane, cpu) for lane in range(2)]
    matches, metrics, end = {}, {}, 0.
    for arm, raw in zip(order, rows[1:], strict=True):
        require(raw['arm'] == arm and raw['clock']['unix_start'] >= end, 'wrong order or overlapping arms')
        _, m = base.phase(slot, raw, 'submit' if cpu else 'both', settings, cpu)
        require(m['repairs'] == m['disputes'] == 0, 'unexpected repairs versus E470')
        updates = [u for lane in raw['lanes'] for u in lane['updates']]
        n = sum(dispatch(u, arm, cpu) for u in updates)
        require((n > 0) == (arm == 'fused'), 'inactive gather treatment')
        if not cpu:
            require(m['learning_s'] + 1e-5 >= m['ppo_s'] + sum(u['timing']['save_s'] for u in updates),
                    'PPO outside learner gates')
        metrics[arm] = dict(m, fused_batches=n)
        matches[arm] = guard.comparable(raw)
        end = raw['clock']['unix_end']
    ref = None if cpu else guard.baseline(slot, tensors if tensors is not None else base.references())
    return dict(slot=slot, order=order, preflight=rows[0], metrics=metrics,
                start=rows[1]['clock']['unix_start'], end=end,
                drift=base.differences(matches['ordinary'], matches['fused']),
                ordinary_vs_e470=None if cpu else base.differences(ref, matches['ordinary']),
                fused_vs_e470=None if cpu else base.differences(ref, matches['fused']))


def summarize(devices):
    require([d['slot'] for d in devices] == [0, 1], 'missing GPU')
    overlap = min(d['end'] for d in devices) - max(d['start'] for d in devices)
    require(overlap > 0, 'disjoint devices')
    exact = all(d[k] == [] for d in devices for k in ('drift', 'ordinary_vs_e470', 'fused_vs_e470'))
    comparisons = {}
    for key in CLOCKS:
        old, new = ([d['metrics'][arm][key] for d in devices] for arm in ARMS)
        require(all(base.positive(x) for x in old + new), 'invalid gather clock')
        comparisons[key] = dict(ratio=sum(old)/sum(new) if exact else None,
                                by_gpu=[a/b for a, b in zip(old, new, strict=True)] if exact else None)
    return dict(devices=devices, exact=exact, comparisons=comparisons, concurrent_span_s=overlap,
                note='Ordinary seconds divided by fused seconds. Each measured arm includes launch, '
                     'two learners, independent verification, both passes and saves. Preflight excluded. '
                     'GPU activity is sampled and CPU usage shared. Repeated deals, no strength panel.')


def report(attempt):
    import gather_plan as plan
    import index_replicates as index
    import integrated_activity as activity
    import queue_gather as trial

    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'wrong gather directory')
    pins = plan.build(check=True)
    names = [j['name'] for j in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    tensors = base.references()
    trace = activity.read_trace(attempt, pins['launch']) if (attempt/'load.jsonl').exists() else None
    intervals = [[], []]
    devices = []
    for slot, name in enumerate(names):
        rows = index.records(attempt, name, receipts[name])
        result = verify(slot, rows, tensors=tensors)
        require(result['order'] == trial.order(slot), 'changed gather order')
        if trace:
            header, ticks = trace
            for arm, raw in zip(result['order'], rows[1:], strict=True):
                clock = raw['clock']
                start = clock['unix_start'] - header['start_unix']
                intervals[slot].append((arm, start, start+clock['seconds']))
                metrics = result['metrics'][arm]
                load = activity.device_phase(header, ticks, slot, raw, metrics)
                metrics.update(active=load['active'], sampled_peak_mib=load['peak_mib'])
        devices.append(dict(name=name, archive=receipts[name], **result))
    return dict(pins=pins, common=activity.common(*trace, intervals) if trace else None, **summarize(devices))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False, indent=2))
