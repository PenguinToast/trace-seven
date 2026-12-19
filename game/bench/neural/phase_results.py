"""Verify both orders of the E309 rollout/learning overlap experiment."""
import argparse
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
from phase_bench import ACTOR_LIMIT, LEARNER_LIMIT, ORDERS, check_case, compare, digest, require
import phase_plan
from training_phases import phase_load, slot_load


def summarize(rows, order, slot, load):
    require(len(rows) == 3 and [r['mode'] for r in rows[:2]] == list(ORDERS[order]),
            'Expected both scheduling trials in the assigned order')
    runs = rows[:2]
    proof = compare(runs, False)
    require(rows[-1] == dict(order=order, cpu_smoke=False, verified=digest(proof))
            and rows[-1]['cpu_smoke'] is False, 'Unverified overlap comparison')
    results = {}
    for trial in runs:
        duration = trial['end'] - trial['start']
        require(all(math.isfinite(v) for v in [duration, trial['unix_start'], trial['unix_end']])
                and 0 < duration <= 1501, 'Invalid process timing')
        window = dict(slot=slot, blocks=[dict(start=trial['unix_start'], end=trial['unix_end'])])
        samples = slot_load(load, [window], slot)
        require(.85 * duration <= samples['sampled_s'] <= duration + .1, 'Incomplete activity samples')
        clocks = dict(rollout=0., learning=0.)
        for run in trial['runs']:
            require(type(run['peak_mib']) is int and 0 < run['peak_mib'] <= 24576 * LEARNER_LIMIT, 'Unexpected GPU allocation')
            for i in (0, 4):
                phases = run['phases'][i:i+4]
                r, c, p, s = [e['clock'] for e in phases]
                require(all(0 < e['reserved'] <= 24576 * 2**20 * ACTOR_LIMIT for e in phases),
                        'Unexpected memory at actor boundary')
                clocks['rollout'] += c - r
                clocks['learning'] += s - p
        overlap = check_case(trial)
        outside = duration + overlap - sum(clocks.values())
        require(outside >= -.001, 'Invalid accounted duration')
        games = sum(p['games'] for p in proof.values())
        choices = sum(p['choices'] for p in proof.values())
        results[trial['mode']] = dict(seconds=duration, games=games, games_h=games*3600/duration,
                                      voluntary_s=choices/duration, overlap_s=overlap, outside_s=outside,
                                      phases_s=clocks, samples=samples,
                                      interiors=phase_load(load, trial, slot, 'phases'))
    return dict(slot=slot, order=order, results=results, proof=proof,
                ratio=results['serial']['seconds']/results['overlap']['seconds'])


def report(attempt):
    require(attempt.parent.resolve() == phase_plan.TARGET.resolve(), 'Expected E309')
    pinned = phase_plan.build(check=True)
    queue, _ = phase_plan.jobs()
    hashes = index.receipts(attempt/'campaign.log', attempt, pinned['launch'], [j['name'] for j in queue])
    devices = []
    for slot, spec in enumerate(queue):
        name = spec['name']
        log = index.records(attempt, name, hashes[name])
        data = summarize(log, spec['args'][-1], slot, attempt / 'load.jsonl')
        devices.append(dict(archive=hashes[name], **data))
    require(devices[0]['proof'] == devices[1]['proof'], 'Different updates across devices')
    return dict(plan=pinned, devices=devices,
                note='Includes both Python launches, self-play, both epochs, verification and saves. '
                     'The second order replays identical deals and adds no strength evidence.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
