"""Verify E491 from the two sealed worker reports, without loading model files.

Run python -IB bench/neural/join_results.py ATTEMPT from game/.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import integrated_results as base
import join_plan as plan
import queue_join as trial
from queue_integrated import require


def check_pass(observed, expected, fallback, bf16):
    """The high fan-in fallback switches link delivery only. Dense bypasses the join."""
    require(fallback in ('none', 'links', 'dense') and type(bf16) is bool
            and type(observed) is dict and all(type(v) is int and v >= 0 for v in observed.values())
            and expected['forward'] == expected['backward'] > 0, 'bad cast route')
    dense = fallback == 'dense'
    n = 0 if dense else expected['forward']
    require(observed == dict(shared=n if bf16 else 0, dense=0 if bf16 else n,
                             board=0 if dense else expected['board'],
                             actions=0 if dense else expected['actions']), 'missed board cast')


def preflight(slot, proof, cpu):
    require(proof['slot'] == slot and proof['device'] == ('cpu' if cpu else 'cuda')
            and proof['simulator'] == (trial.base.WINDOWS if cpu else trial.base.SIM)
            and proof['precision'] == 'high' and proof['cancellation'] is True
            and (proof['tape'], proof['deal'], proof['verified_rows']) == (trial.TAPE, trial.DEAL, 186939)
            and len(proof['checks']) == 2, 'missing preflight')
    for item, amp in zip(proof['checks'], (True, False), strict=True):
        coverage = item['coverage']
        require(item['bf16'] is amp and item['compared'] == 1031 and coverage['observations'] == 631
                and coverage['fallback'] == 'links' and coverage['peaks'] == [30, 32]
                and coverage['maxima'] == [155, 23]
                and len(coverage['passes']) == 2 and coverage['passes'][0] == coverage['passes'][1],
                'incomplete gradient check')
        combined = {k: sum(row[k] for row in coverage['passes']) for k in ('board', 'actions', 'forward', 'backward')}
        require(combined == dict(board=198400, actions=29440, forward=2, backward=2),
                'changed gradient check shapes')
        check_pass(item['counts'], combined, coverage['fallback'], amp)


def dispatch(row, arm, cpu):
    route = row['timing']['join_cast']
    enabled = arm == 'shared'
    require(arm in trial.ARMS and route['enabled'] is enabled and type(route['passes']) is list
            and len(route['passes']) == (2 if enabled else 0), 'wrong board cast arm')
    if not enabled:
        return 0
    proof = row['routes']['ordered_ppo']
    for counts, expected in zip(route['passes'], proof['passes'], strict=True):
        check_pass(counts, expected, proof['fallback'], not cpu)
    return sum(p['shared'] for p in route['passes'])


# The original listener set needed a recovery in E428 A0/1 and B0/3.
# E470 is the independent reference with exactly the E491 E459 rules.
E470 = ('e3f388e6fe1fbc540f379aac489a2c994fec9b333d8a9b31a3529979c85ecaf2',
        'e7b825c53f5e1de26fb62b5751e4deb5501bee32dd4f8e72c2d6fc3ed16eb987')


def baseline(slot, settings, tensors):
    attempt, = base.plan.TARGET.glob('attempt-*')
    names = [j['name'] for j in base.plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, base.plan.LAUNCH, names)
    require(receipts == dict(zip(names, E470, strict=True)), 'different E470 terminal archives')
    rows = index.records(attempt, names[slot], E470[slot])
    result = base.verify(slot, rows, tensors=tensors)
    require(not any(result['drift'].values()), 'unmatched E470 reference')
    stock, = (r for r in rows if r['mode'] == 'stock')
    return base.phase(slot, stock, 'stock', settings, False)[0]


def verify(slot, rows, cpu=False, tensors=None):
    require(len(rows) == 3, 'missing preflight or arm')
    preflight(slot, rows[0], cpu)
    settings = [base.expected(slot, lane, cpu) for lane in range(2)]
    matches, metrics, end = {}, {}, 0.
    for arm, raw in zip(trial.order(slot), rows[1:], strict=True):
        require(raw['arm'] == arm and raw['clock']['unix_start'] >= end, 'wrong order or overlap')
        matches[arm], metrics[arm] = base.phase(slot, raw, 'stock', settings, cpu)
        n = sum(dispatch(update, arm, cpu) for lane in raw['lanes'] for update in lane['updates'])
        require((n > 0) == (arm == 'shared' and not cpu), 'inactive shared CUDA read')
        metrics[arm]['shared_batches'] = n
        end = raw['clock']['unix_end']
    reference = None if cpu else base.differences(
        [base.reference(slot, lane, i, tensors) for lane in range(2) for i in range(4)], matches['ordinary'])
    return dict(slot=slot, order=trial.order(slot), metrics=metrics, start=rows[1]['clock']['unix_start'],
                end=end, drift=base.differences(matches['ordinary'], matches['shared']), stock_vs_e428=reference,
                stock_vs_e470=None if cpu else base.differences(baseline(slot, settings, tensors),
                                                               matches['ordinary']))


def summarize(devices):
    require([d['slot'] for d in devices] == [0, 1], 'missing GPU')
    overlap = min(d['end'] for d in devices) - max(d['start'] for d in devices)
    require(overlap > 0, 'disjoint devices')
    exact = all(d['drift'] == [] and d['stock_vs_e470'] == [] for d in devices)
    comparison = {}
    for key in ('seconds', 'ppo_s'):
        stock, shared = ([d['metrics'][arm][key] for d in devices] for arm in trial.ARMS)
        comparison[key] = dict(ratio=sum(stock)/sum(shared) if exact else None,
                               by_gpu=[a/b for a, b in zip(stock, shared)] if exact else None)
    return dict(devices=devices, exact=exact, comparisons=comparison, concurrent_span_s=overlap,
                note='Require the E470 stock reference with the same simulator. E428 drift is separate. '
                     'Separate gradient preflight excluded. Each arm includes a fresh launch, two learners, '
                     'verification, recovery, both PPO passes and saves. Same deals repeated. No promotion.')


def report(attempt):
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'wrong join directory')
    pins = plan.build(check=True)
    names = [j['name'] for j in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    tensors = base.references()
    results = []
    for i, name in enumerate(names):
        rows = index.records(attempt, name, receipts[name])
        results.append(dict(name=name, archive=receipts[name], **verify(i, rows, tensors=tensors)))
    return dict(pins=pins, **summarize(results))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False, indent=2))
