"""E372. Compare two complete, paired duplex schedules on the same two GPUs.

From game/: python -B bench/neural/cycle_results.py ATTEMPT_A ATTEMPT_B
Use --controller LOG for a single controller log covering both plans.
"""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cycle_plan
from dual_report import digest, require
import duplex_clock
from duplex_evidence import PROTOCOL, verify_lane
import duplex_plan as base
import duplex_results
import heads_replicates as heads
from training_phases import phase_load, slot_load


MODES = ('serial', 'overlap')
AUDIT_TIMES = ('native_s', 'recovery_s', 'audit_s')


def _hash(obj):
    return digest(json.dumps(obj, sort_keys=True, separators=(',', ':'), allow_nan=False).encode())


def proof(files, key):
    """Compare all committed payloads after verify_lane has bound their raw hashes."""
    marker = json.loads(files[key+'.ready.json'])
    raw = files[key+'.audit.json']
    committed = marker['files']
    require(digest(raw) == committed['.audit.json'], key+' wrong raw audit')
    audit = json.loads(raw)
    for k in AUDIT_TIMES:
        del audit[k]
    committed['.audit.json'] = _hash(audit)
    update, = (r for r in marker['log'] if 'iteration' in r)
    del update['decisions_per_second']
    epochs = [r['ppo'] for r in marker['log'] if 'ppo' in r]
    # The behavior digest includes the exact credited PPO inputs. Compare the
    # checkpoint bytes and generator states as well as both reported passes.
    return dict(checkpoint=committed['.pt'], schedule=committed['.json'],
                actions=committed['.choices.json'], audit=committed['.audit.json'],
                rollout=update['rollout_sha256'], behavior=update['behavior_sha256'],
                update=_hash(update), ppo=_hash(epochs), files=_hash(committed),
                resume=_hash([marker[k] for k in ('identity', 'cpu', 'cuda', 'shuffle')]))


def _mode(job, files, queue, index, slot):
    args = job['args']
    mode = MODES[index ^ slot]
    require('cycle.json' in files and job['name'] == list(base.SEEDS)[slot]
            and args[2:5] == ['--duplex', '--cycle', mode] and args.count('--cycle') == 1
            and queue['args'] == args[1:3]+args[5:]
            and json.loads(files['cycle.json']) == {'cycle': mode}, 'Wrong cycle or queue arguments')
    return mode


def schedule(clock, files, runs, mode):
    totals = duplex_clock.verify(clock, files, runs)
    events = [e for run in clock['runs'] for e in run['events']]
    starts = {e['index']: e['clock'] for e in events if e['event'] == 'rollout'}
    saved = {e['index']: e['clock'] for e in events if e['event'] == 'saved'}
    overlap = totals['overlap_s']
    if mode == 'serial':
        # A collector can start in the gap *before* its predecessor starts
        # learning. Zero measured overlap alone would miss this invalid order.
        require(overlap == 0 and all(starts[i] >= saved[i-1] for i in range(1, len(starts))),
                'Serial rollout before prior save')
    else:
        require(mode == 'overlap' and overlap > 0, 'No simultaneous learning and collection')
    waits = {k+'_s': sum(e['wait_s'] for e in events if e['event'] == k)
             for k in ('rollout', 'learning')}
    intervals = dict(rollout_only_s=totals['rollout_s']-overlap,
                     learning_only_s=totals['learning_s']-overlap,
                     both_s=overlap, outside_s=totals['outside_s'])
    return totals, intervals, waits


def device(attempt, job, sha, slot, pins, index):
    name, args = job['name'], job['args']
    files, hashes = heads.read_archive(attempt/(name+'.tar.gz'), job, sha)
    queue, study = (json.loads(files[k+'.json']) for k in ('queue', 'study'))
    mode = _mode(job, files, queue, index, slot)
    perf = study['performance']
    require(queue['worker'] == base.WORKER and queue['trial'] == base.TRIAL
            and queue['parent'] == pins[args[args.index('--scratch')+1]]
            and queue['simulator'] == pins[PROTOCOL.exe] and '4090' in queue['device']
            and perf.keys() == PROTOCOL.arms.keys(), 'Changed trainer, parent, device or simulator')
    runs, openings, endpoints, evidence = {}, {}, {}, {}
    for i, seed in enumerate(base.SEEDS[name]):
        label, lane = f'{name}-{i}', f'lane{i}'
        key = lane+'-workload.json'
        require(hashes[key] == base.WORKLOADS[label], 'Changed training workload')
        rounds = heads.workload(files[key], label, PROTOCOL, links='current')
        pairs = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
        require(digest(pairs) == base.REGISTRATIONS, 'Changed registration order')
        runs[lane], first = verify_lane(files, hashes, queue, i, rounds, seed, perf[lane])
        openings[lane] = {k: first[k] for k in ('rollout', 'actions', 'behavior')}
        evidence[lane] = [proof(files, f'{lane}/{j:04d}') for j in range(len(rounds))]
        endpoints[lane] = evidence[lane][-1]['checkpoint']
    clock = study['clock']
    totals, intervals, waits = schedule(clock, files, runs, mode)
    window = dict(start=clock['unix_start'], end=clock['unix_end'])
    monitor = attempt/'load.jsonl'
    samples = slot_load(monitor, [dict(slot=slot, blocks=[window])], slot)
    require(.85 * totals['seconds'] <= samples['sampled_s'] <= totals['seconds']+.1,
            'Incomplete GPU coverage')
    # These are summed process timers. The rollout wait occurs in StreamAudit
    # construction, the learning wait inside Resident construction.
    child = {k: sum(p[k] for p in perf.values()) for k in AUDIT_TIMES}
    child.update({k: sum(run['seconds'][k] for run in runs.values())
                  for k in ('rollout_s', 'credit_s', 'staging_s', 'epochs_s', 'save_s')})
    require(child['native_s'] >= waits['rollout_s'] and child['staging_s'] >= waits['learning_s'],
            'Gate wait exceeds its containing timer')
    child.update(native_excl_wait_s=child['native_s']-waits['rollout_s'],
                 staging_excl_wait_s=child['staging_s']-waits['learning_s'])
    fields = ('games', 'decisions', 'epochs', 'updates', 'replayed', 'disputed', 'reused_credit_rounds')
    training = {lane: {k: run[k] for k in fields} for lane, run in runs.items()}
    return dict(slot=slot, job=name, mode=mode, seeds=base.SEEDS[name], archive=sha,
                initial=hashes['scratch.pt'], queue=_hash(queue), openings=openings,
                endpoints=endpoints, proof=evidence, training=training, window=window,
                totals=totals, intervals=intervals, waits=waits, child_seconds=child,
                samples=samples, phases=phase_load(monitor, clock, slot, 'events'))


def _devices(attempt):
    # slot_load also checks the monitor's identity record and stable ordering.
    with (attempt/'load.jsonl').open(encoding='utf8') as src:
        ids = json.loads(next(src))['devices']
    require(len(set(ids)) == len(ids) == 2 and ids == sorted(ids)
            and all(re.fullmatch('GPU-[a-fA-F0-9-]{36}', k) for k in ids),
            'Expected two fixed physical GPUs')
    return ids


def _campaign(attempt, index, controller):
    target = cycle_plan.TARGETS[index]
    require(attempt.parent.resolve() == target.resolve(), 'Unexpected E372 attempt order')
    cycle_plan.build(index, check=True)
    protocol = replace(PROTOCOL, root=target.name, seeds=base.SEEDS,
                       manifest=cycle_plan.PLANS[index], launch=cycle_plan.LAUNCHES[index])
    jobs, pins = heads.plan(attempt.parent, study=protocol)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=protocol)
    return [device(attempt, job, receipts[job['name']], i, pins, index) for i, job in enumerate(jobs)]


def _activity(samples):
    count = sum(r['samples'] for r in samples)
    return dict(samples=count, sampled_s=sum(r['sampled_s'] for r in samples),
                util_pct=(sum(r['samples']*r['gpu']['util_pct']['mean'] for r in samples if r['samples'])
                          / count if count else None))


def pooled(devices):
    stats = duplex_results.pooled(devices)
    for key in ('intervals', 'waits', 'child_seconds'):
        stats[key] = {k: sum(d[key][k] for d in devices) for k in devices[0][key]}
    stats['activity'] = _activity([d['samples'] for d in devices])
    stats['phases'] = {k: _activity([d['phases'][k] for d in devices if k in d['phases']])
                       for k in sorted(set().union(*(d['phases'] for d in devices)))}
    return stats


def compare(a, b):
    require(len(a) == len(b) == 2 and max(d['window']['end'] for d in a) <= min(d['window']['start'] for d in b),
            'Expected two sequential E372 plans')
    pairs = []
    for slot, (first, second) in enumerate(zip(a, b, strict=True)):
        require(first['slot'] == second['slot'] == slot and first['mode'] == MODES[slot]
                and second['mode'] == MODES[1-slot], 'Wrong crossover order')
        for key in ('job', 'seeds', 'initial', 'queue', 'endpoints', 'openings', 'proof'):
            require(first[key] == second[key], f'Slot {slot} diverged on {key}')
        runs = {d['mode']: d for d in (first, second)}
        ratio = runs['serial']['totals']['seconds']/runs['overlap']['totals']['seconds']
        pairs.append(dict(slot=slot, order=list(runs), speedup=ratio, runs=runs))
    totals = {m: pooled([p['runs'][m] for p in pairs]) for m in MODES}
    return dict(devices=pairs, pooled=totals,
                speedup=totals['serial']['gpu_seconds']/totals['overlap']['gpu_seconds'],
                note='Same four streams replayed twice. Speedup is serial / overlap GPU-seconds. '
                     'Disjoint intervals include startup and teardown in outside_s. Child timers include '
                     'gate waits. Native, recovery and residual audit are inside rollout. Activity means '
                     'are poll-weighted. Phase activity excludes boundary polls.')


def report(a, b, controller=None):
    require(_devices(a) == _devices(b), 'Physical GPU assignments changed')
    return compare(_campaign(a, 0, controller), _campaign(b, 1, controller))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('a', type=Path)
    parser.add_argument('b', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.a, args.b, args.controller), indent=2, allow_nan=False))
