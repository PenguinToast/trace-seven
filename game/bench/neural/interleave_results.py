"""Verify both E312 process timelines, wall costs and activity from terminal archives."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import interleave_plan as plan
from native_interleave import REFERENCE, compare, require, timeline
from training_phases import phase_load, slot_load


def summarize(rows, order, slot, load):
    require(len(rows) == 3, 'Expected two trials and one receipt')
    result = compare(rows[:2], order)
    require(rows[2] == dict(order=order, cpu_smoke=False, verified=result)
            and rows[2]['cpu_smoke'] is False, 'Unverified E312 trials')
    modes = {}
    for trial in rows[:2]:
        mode = trial['mode']
        stats = timeline(trial)
        window = dict(slot=slot, blocks=[dict(start=trial['unix_start'], end=trial['unix_end'])])
        samples = slot_load(load, [window], slot)
        seconds = stats['seconds']
        require(.85 * seconds <= samples['sampled_s'] <= seconds + .1, 'Incomplete activity samples')
        modes[mode] = dict(**stats, games=2 * REFERENCE['games'],
                           games_h=2 * REFERENCE['games'] * 3600 / seconds,
                           voluntary_s=2 * REFERENCE['choices'] / seconds, samples=samples,
                           interiors=phase_load(load, trial, slot, 'events'))
    return dict(slot=slot, order=order, results=modes, ratio=modes['serial']['seconds']/modes['overlap']['seconds'])


def report(attempt):
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Expected E312')
    pinned = plan.build(check=True)
    queue, _ = plan.jobs()
    hashes = index.receipts(attempt/'campaign.log', attempt, pinned['launch'], [j['name'] for j in queue])
    devices = []
    for slot, spec in enumerate(queue):
        name = spec['name']
        log = index.records(attempt, name, hashes[name])
        data = summarize(log, spec['args'][-1], slot, attempt/'load.jsonl')
        devices.append(dict(archive=hashes[name], **data))
    return dict(plan=pinned, devices=devices,
                note='Process times include both trainer startups, Rust rollouts, independent verification, '
                     'staging, learning and saves. Duplicate copies measure speed only.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
