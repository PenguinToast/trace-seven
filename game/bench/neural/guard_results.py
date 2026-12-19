"""Check E498 host guard coverage and matched E470 training on both devices.

Run python -IB bench/neural/guard_results.py ATTEMPT from game/.
Only read sealed evidence. No returned executable, library or model is run.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import integrated_activity as activity
import integrated_results as base
import queue_guard as trial
from join_results import E470
from queue_integrated import require


ARMS = ('python', 'rust')
CLOCKS = ('seconds', 'native_s', 'guard_s', 'rollout_s', 'learning_s', 'ppo_s')


def coverage(update, arm, cpu):
    """Check every frame, including dynamic and wide graph fallbacks."""
    routes = update['routes']
    proof = routes.get('host_guard')
    require(routes['replayed'] == routes['disputed'] == [], 'guard comparison requires no repairs')
    counts = ('frames', 'rows', 'peak', 'sends')
    require(type(proof) is dict and set(proof) == {*counts, 'guard', 'signature'}
            and proof['guard'] == arm and index.sha256(proof['signature'])
            and all(type(proof[k]) is int for k in counts)
            and 0 < proof['frames'] <= proof['rows'] <= proof['frames'] * (2 if cpu else 384)
            and proof['rows'] == update['match']['steps']
            and 1 <= proof['peak'] <= 32767 and proof['sends'] >= 0, 'incomplete host guard')
    # With no repairs, the ordered learner independently inspects exactly these
    # boards. Each live row can send at most once in each of two columns.
    live = update['match']['ppo'][0]['padding']['board']['live']
    require(proof['peak'] == max(routes['ordered_ppo']['peaks'])
            and proof['peak'] - 1 <= proof['sends'] <= 2*live, 'guard disagrees with resident boards')
    actor = routes['ordered_actor']
    if cpu:
        require(actor is None, 'unexpected CPU actor')
    else:
        require(proof['frames'] == sum(actor['frames']) and actor['discarded'] == [0, 0]
                and base.positive(actor['guard_s']), 'wrong actor coverage')
    return {k: v for k, v in proof.items() if k != 'guard'}


def add_costs(metrics, clock, updates):
    # StreamAudit starts the native timer before taking the collector gate.
    waits = [event['wait_s'] for child in clock['runs'] for event in child['events']
             if event['event'] == 'rollout']
    require(len(waits) == len(updates), 'missing rollout waits')
    metrics['rollout_wait_s'] = sum(waits)
    for key in ('native_s', 'recovery_s', 'audit_s', 'credit_s', 'save_s'):
        metrics[key] = sum(u['timing'][key] for u in updates)
    for wait, update in zip(waits, updates, strict=True):
        guard = update['routes']['ordered_actor']['guard_s']
        require(0 <= wait and guard <= update['timing']['native_s'] - wait,
                'guard outside active native time')
    metrics['native_s'] -= metrics['rollout_wait_s']
    metrics['learner_other_s'] = metrics['learning_s'] - metrics['ppo_s'] - metrics['save_s']
    require(metrics['learner_other_s'] >= -1e-5, 'PPO outside learner gates')
    metrics['guard_per_frame_us'] = 1e6 * metrics['guard_s'] / metrics['guard_frames']


def comparable(raw):
    """Compare the complete accepted trajectories and dispatch, excluding timers."""
    evidence = []
    for lane in raw['lanes']:
        for u in lane['updates']:
            routes = u['routes']
            actor = routes['ordered_actor']
            evidence.append(dict(u['match'], ordered_ppo=routes['ordered_ppo'],
                                 ordered_submit=routes['ordered_submit'],
                                 ordered_actor=None if actor is None else
                                 {k: v for k, v in actor.items() if k != 'guard_s'}))
    return evidence


def baseline(slot, tensors):
    """Pin the E470 both arm with the same E459 simulator and ordered routing."""
    attempt, = base.plan.TARGET.glob('attempt-*')
    names = [j['name'] for j in base.plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, base.plan.LAUNCH, names)
    require(receipts == dict(zip(names, E470, strict=True)), 'different E470 terminal archives')
    rows = index.records(attempt, names[slot], E470[slot])
    result = base.verify(slot, rows, tensors=tensors)
    require(not any(result['drift'].values()), 'unmatched E470 reference')
    both, = (r for r in rows if r['mode'] == 'both')
    return comparable(both)


def verify(slot, rows, cpu=False, tensors=None):
    order = trial.order(slot, cpu)
    library = trial.WINDOWS if cpu else trial.LINUX
    require(tuple(order) == (ARMS[::-1] if slot else ARMS) and len(rows) == 2
            and index.sha256(library), 'missing guard arm or library')
    settings = [base.expected(slot, lane, cpu) for lane in range(2)]
    metrics, matches, paired, end = {}, {}, {}, 0.
    for arm, raw in zip(order, rows, strict=True):
        require(raw.get('guard') == arm and raw.get('library') == library
                and raw['clock']['unix_start'] >= end, 'wrong guard, library or phase order')
        _, m = base.phase(slot, raw, 'submit' if cpu else 'both', settings, cpu)
        updates = [u for lane in raw['lanes'] for u in lane['updates']]
        proofs = [coverage(u, arm, cpu) for u in updates]
        m.update(guard_frames=sum(p['frames'] for p in proofs), guard_rows=sum(p['rows'] for p in proofs),
                 peak=max(p['peak'] for p in proofs), sends=sum(p['sends'] for p in proofs))
        if not cpu:
            add_costs(m, raw['clock'], updates)
        metrics[arm] = m
        matches[arm] = comparable(raw)
        paired[arm] = [dict(row, host_guard=proof) for row, proof in zip(matches[arm], proofs, strict=True)]
        end = raw['clock']['unix_end']
    ref = None if cpu else baseline(slot, tensors if tensors is not None else base.references())
    return dict(slot=slot, order=order, metrics=metrics, start=rows[0]['clock']['unix_start'], end=end,
                drift=base.differences(paired['python'], paired['rust']),
                python_vs_e470=None if cpu else base.differences(ref, matches['python']),
                rust_vs_e470=None if cpu else base.differences(ref, matches['rust']))


def check_report(slot, rows, cpu=True):
    result = verify(slot, rows, cpu=cpu)
    require(not any(result[key] for key in ('drift', 'python_vs_e470', 'rust_vs_e470')),
            'guard parity failure')
    return result


def summarize(devices):
    require([d['slot'] for d in devices] == [0, 1], 'missing GPU')
    overlap = min(d['end'] for d in devices) - max(d['start'] for d in devices)
    require(overlap > 0, 'disjoint devices')
    exact = all(d[key] == [] for d in devices for key in ('drift', 'python_vs_e470', 'rust_vs_e470'))
    comparisons = {}
    for key in CLOCKS:
        old, new = ([d['metrics'][arm][key] for d in devices] for arm in ARMS)
        comparisons[key] = dict(ratio=sum(old)/sum(new) if exact else None,
                                by_gpu=[a/b for a, b in zip(old, new, strict=True)] if exact else None)
    return dict(devices=devices, exact=exact, comparisons=comparisons, concurrent_span_s=overlap,
                note='Ratios are Python seconds divided by Rust seconds on matched deals. Device wall '
                     'includes launch, independent audits, two PPO passes and saves. Native time excludes '
                     'rollout waits and includes guard time. Collection and learning can overlap. '
                     'GPU activity is sampled. CPU usage is shared. No strength test or promotion.')


def report(attempt):
    import guard_plan as plan

    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'wrong guard directory')
    pins = plan.build(check=True)
    names = [j['name'] for j in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    tensors = base.references()
    trace = activity.read_trace(attempt, pins['launch']) if (attempt/'load.jsonl').exists() else None
    intervals = [[], []]
    results = []
    for slot, name in enumerate(names):
        rows = index.records(attempt, name, receipts[name])
        result = verify(slot, rows, tensors=tensors)
        if trace:
            header, ticks = trace
            for arm, raw in zip(result['order'], rows, strict=True):
                clock = raw['clock']
                start = clock['unix_start'] - header['start_unix']
                intervals[slot].append((arm, start, start+clock['seconds']))
                metrics = result['metrics'][arm]
                load = activity.device_phase(header, ticks, slot, raw, metrics)
                metrics.update(active=load['active'], sampled_peak_mib=load['peak_mib'])
        results.append(dict(name=name, archive=receipts[name], **result))
    return dict(pins=pins, common=activity.common(*trace, intervals) if trace else None, **summarize(results))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False, indent=2))
