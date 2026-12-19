"""Account for unique E348 updates, once per GPU clock, on verified terminal archives."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import duplex_clock
from duplex_evidence import PROTOCOL, verify_lane
import duplex_plan as plan
import heads_replicates as heads
from training_phases import slot_load, phase_load


def device(attempt, job, sha, slot, pins):
    name, args = job['name'], job['args']
    files, hashes = heads.read_archive(attempt/(name+'.tar.gz'), job, sha)
    queue, experiment, study = (json.loads(files[k+'.json']) for k in ('queue', 'experiment', 'study'))
    initial = hashes['scratch.pt']
    seeds = plan.SEEDS[name]
    require(queue['args'] == args[1:] and queue['worker'] == plan.WORKER and queue['trial'] == plan.TRIAL
            and queue['parent'] == pins[args[args.index('--scratch')+1]]
            and queue['simulator'] == pins[PROTOCOL.exe] and '4090' in queue['device']
            and queue['parent'] != initial, 'Unexpected device, policy or simulator')
    schedules = {k: v for k, v in plan.WORKLOADS.items() if k.startswith(name+'-')}
    require(experiment == dict(parent=queue['parent'], initial=initial, workloads=schedules, seeds=list(seeds),
                               profile='v9-pass', teacher_free=True, simultaneous=True)
            and study['performance'].keys() == PROTOCOL.arms.keys(), 'Changed simultaneous experiment')
    runs, openings, endpoints = {}, {}, {}
    for i, seed in enumerate(seeds):
        label, lane = f'{name}-{i}', f'lane{i}'
        key = lane+'-workload.json'
        require(hashes[key] == schedules[label], 'Changed training workload')
        rounds = heads.workload(files[key], label, PROTOCOL, links='current')
        pairs = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
        require(digest(pairs) == plan.REGISTRATIONS, 'Changed registration order')
        runs[lane], first = verify_lane(files, hashes, queue, i, rounds, seed, study['performance'][lane])
        openings[lane] = {k: first[k] for k in ('rollout', 'actions', 'behavior')}
        endpoints[lane] = hashes[f'{lane}/{PROTOCOL.rounds-1:04d}.pt']
    clock = study['clock']
    stats = duplex_clock.verify(clock, files, runs)
    window = dict(slot=slot, blocks=[dict(start=clock['unix_start'], end=clock['unix_end'])])
    monitor = attempt/'load.jsonl'
    samples = slot_load(monitor, [window], slot)
    require(.85 * stats['seconds'] <= samples['sampled_s'] <= stats['seconds']+.1, 'Incomplete GPU coverage')
    return dict(slot=slot, job=name, seeds=seeds, archive=sha, initial=initial, endpoints=endpoints,
                openings=openings, training=runs, samples=samples, totals=stats,
                phases=phase_load(monitor, clock, slot, 'events'))


def pooled(devices):
    a, b = devices
    require(a['initial'] == b['initial'] and len({x for d in devices for x in d['seeds']}) == 4
            and len({h for d in devices for h in d['endpoints'].values()} | {a['initial']}) == 5
            and all(len({s[k] for d in devices for s in d['openings'].values()}) == 4
                    for k in ('rollout', 'actions', 'behavior')), 'Repeated training stream or changed initial policy')
    seconds = sum(d['totals']['seconds'] for d in devices)
    count = sum(d['totals']['games'] for d in devices)
    decisions = sum(lane['decisions'] for d in devices for lane in d['training'].values())
    return dict(games=count, gpu_seconds=seconds, games_per_gpu_hour=count*3600/seconds,
                decisions=decisions, decisions_per_gpu_second=decisions/seconds)


def report(attempt):
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Expected E348')
    plan.build(check=True)
    protocol = replace(PROTOCOL, root=plan.TARGET.name, seeds=plan.SEEDS, manifest=plan.PLAN, launch=plan.LAUNCH)
    jobs, pins = heads.plan(attempt.parent, study=protocol)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=protocol)
    devices = [device(attempt, job, receipts[job['name']], i, pins) for i, job in enumerate(jobs)]
    return dict(devices=devices, pooled=pooled(devices),
                note='Two simultaneous learners per GPU. Includes child startup, independent audits, repair, '
                     'credit, staging, two PPO passes and saves. Excludes parent conversion and archival. '
                     'No interrupted run earns a throughput result.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
