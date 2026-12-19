"""Attribute the dual 4090 trace to E470 or E491 after independent verification.

From game/ run python -IB bench/neural/integrated_activity.py ATTEMPT.
Clock windows include launch and exit. The shared cgroup is measured once
over each intersection, never attributed in full to one device or the other.
"""
import argparse
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve_activity import measure
from dual_report import require
import gpu_load
import index_replicates as index
import integrated_results
import join_results


def read_trace(attempt, launch):
    with (attempt/'load.jsonl').open() as stream:
        header = json.loads(next(stream))
        rows = [json.loads(line) for line in stream]
    ids = header['devices']
    require(json.loads((attempt/'deployed.json').read_bytes()) ==
            dict(key=launch, devices=ids, attempt=attempt.name) and len(set(ids)) == len(ids) == 2
            and rows[-1].get('end') == 'stop' and header['interval'] == 2
            and all('error' not in row for row in rows), 'Missing complete two-device trace')
    ticks = [row for row in rows if 'gpu' in row]
    require(ticks and all(set(row['gpu']) == set(ids)
                          and all(0 <= gpu['util_pct'] <= 100 for gpu in row['gpu'].values())
                          for row in ticks)
            and all(0 < b['t']-a['t'] < 4 for a, b in zip(ticks, ticks[1:])), 'Incomplete GPU sampling')
    return header, ticks


def device_phase(header, ticks, slot, record, metrics):
    clock = record['clock']
    require(clock['seconds'] == metrics['seconds'] and record['slot'] == slot, 'Wrong training phase')
    device = header['devices'][slot]
    anchor = clock['start'] + (header['start_unix'] - clock['unix_start'])
    samples = [(anchor+r['t'], r['gpu'][device]) for r in ticks]
    require(samples[0][0] <= clock['start'] and samples[-1][0]+4 >= clock['end'], 'Missing device coverage')
    study = dict(clock=clock, panels=[])
    phases = measure(study, samples, dict(metrics, through_panels_s=metrics['seconds']))
    active = {key: phases[key] for key in ('training', 'both', 'collector', 'learner', 'outside')}
    updates = [u for lane in record['lanes'] for u in lane['updates']]
    require(len(updates) == 8 and metrics['games'] == len(updates)*432, 'Wrong number of updates')
    times = [u['timing'] for u in updates]
    costs = {key: sum(t[key] for t in times) for key in (
        'native_s', 'recovery_s', 'audit_s', 'credit_s', 'save_s')}
    # The native clock begins before the rollout gate in StreamAudit.
    # The second child can wait almost a whole update at this point.
    gates = [event for child in clock['runs'] for event in child['events'] if event['event'] == 'rollout']
    require(len(gates) == len(times) and all(0 <= event['wait_s'] <= t['native_s']
            for event, t in zip(gates, times, strict=True)), 'Invalid rollout waits')
    costs['rollout_wait_s'] = sum(event['wait_s'] for event in gates)
    costs['native_s'] -= costs['rollout_wait_s']
    costs['ppo_s'] = sum(sum(t['epochs_s']) for t in times)
    require(math.isclose(costs['ppo_s'], metrics['ppo_s']), 'Wrong PPO clock')
    # The logged staging interval includes a wait for the other learner.
    # Use gate totals directly. Counts exclude waiting before a gate opens.
    costs['learner_other_s'] = metrics['learning_s'] - costs['ppo_s'] - costs['save_s']
    require(costs['learner_other_s'] >= -1e-5, 'PPO outside learner gates')
    return dict(games_h=metrics['games_h'], voluntary_s=metrics['voluntary_s'], active=active,
                per_update={key: value/len(times) for key, value in costs.items()},
                peak_mib=max(row['memory_mib'] for t, row in samples if clock['start'] <= t < clock['end']))


def common(header, ticks, intervals):
    """In opposite orders the same device phase can overlap two other phases."""
    result = []
    for left, a, b in intervals[0]:
        for right, c, d in intervals[1]:
            begin, end = max(a, c), min(b, d)
            if begin >= end:
                continue
            rows = [r for r in ticks if begin <= r['t'] < end]
            paired = gpu_load._aggregate(rows, header['devices'], header['interval'], False)
            result.append(dict(arms=[left, right], seconds=end-begin, samples=len(rows),
                               sampled_s=paired['sampled_s'], container=paired['container'],
                               both_ge80=paired['both_ge80_fraction']))
    return result


def report(attempt):
    source, = [m for m in (integrated_results, join_results)
               if m.plan.TARGET.resolve() == attempt.parent.resolve()]
    proof = source.report(attempt)
    header, ticks = read_trace(attempt, proof['pins']['launch'])
    intervals = [[], []]
    results = []
    for slot, device in enumerate(proof['devices']):
        records = index.records(attempt, device['name'], device['archive'])
        if source is join_results:
            records = records[1:]  # Exclude the separate preflight process.
        phases = {}
        for arm, row in zip(device['order'], records, strict=True):
            clock = row['clock']
            start = clock['unix_start'] - header['start_unix']
            intervals[slot].append((arm, start, start+clock['seconds']))
            phases[arm] = device_phase(header, ticks, slot, row, device['metrics'][arm])
        results.append(phases)
    return dict(launch=proof['pins']['launch'], devices=results, common=common(header, ticks, intervals),
                comparisons=proof['comparisons'],
                note='Sampled kernel activity. CPU usage shared across workloads. Native, credit and '
                     'recovery can overlap PPO in the other learner. Clocks must not be added.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False, indent=2))
