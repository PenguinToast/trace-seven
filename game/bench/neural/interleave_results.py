"""Verify both E312 process timelines, wall costs and activity from terminal archives."""
import argparse
import hashlib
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
    return measured(rows[:2], order, slot, load)


def measured(rows, order, slot, load):
    modes = {}
    for trial in rows:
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


def rejected_pair(raw, order, reference):
    """Explain the rejected comparison without replacing the original receipt."""
    from native_interleave import ORDERS

    lines = raw.splitlines()
    require(2 < len(lines) and lines[2] == b'Traceback (most recent call last):'
            and lines[-1] == b'RuntimeError: Changed teacher-free actions, receipts, epochs or checkpoint'
            and reference != REFERENCE and dict(reference, complete=REFERENCE['complete']) == REFERENCE,
            'Expected only the E312 serialized checkpoint mismatch')
    trials = [json.loads(line) for line in lines[:2]]
    require([t['mode'] for t in trials] == list(ORDERS[order]) and trials[0]['end'] <= trials[1]['start'],
            'Unexpected phase order')
    for t in trials:
        timeline(t)
        require(all(run['proof'] == reference for run in t['runs']), 'Unexplained trajectory or checkpoint')
    return trials


def diagnose(attempt, original):
    from interleave_metadata import derive
    from menu_plan import REFEREE_LAUNCH

    require(attempt.parent.resolve() == plan.TARGET.resolve()
            and original.parent.resolve() == plan.SOURCE.resolve(), 'Expected E312 and E310')
    pinned = plan.build(check=True)
    sources = ['referee-a-scratch', 'referee-b-scratch']
    hashes = index.receipts(original/'campaign.log', original, REFEREE_LAUNCH, sources)
    left, right = [derive(original/(name+'.tar.gz'), hashes[name]) for name in sources]
    require(left == right, 'E310 arms disagree about checkpoint aliasing')
    controller = (attempt/'campaign.log').read_text().splitlines()
    require(controller[0].split() == ['dual', 'plan', plan.TARGET.name, pinned['launch']]
            and controller[1].replace(chr(92), '/').endswith('/'+attempt.name)
            and not any(' completed ' in line or ' backed up ' in line for line in controller),
            'Not a rejected benchmark')
    devices = []
    for slot, job in enumerate(plan.jobs()[0]):
        name, order = job['name'], job['args'][-1]
        raw = (attempt/(name+'.failed.log')).read_bytes()
        sha = hashlib.sha256(raw).hexdigest()
        require(len(raw) <= 65536 and any(s.startswith(f'device {slot} {name} ') for s in controller)
                and [s.split()[2] for s in controller if s.startswith('rejected '+name+' ')] == [sha],
                'Changed device or rejection record')
        trials = rejected_pair(raw, order, left)
        devices.append(dict(rejected_sha256=sha, **measured(trials, order, slot, attempt/'load.jsonl')))
    return dict(plan=pinned, reference_archives=hashes, original=REFERENCE, derived=left,
                accepted=False, devices=devices,
                note='Post hoc timing diagnostic on duplicate work. The unmodified comparison failed. '
                     'All eight runs match the independently reconstructed string memoization.')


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
    parser.add_argument('--diagnose-against', type=Path, help='Original E310 attempt for rejected timing only')
    args = parser.parse_args()
    data = diagnose(args.attempt, args.diagnose_against) if args.diagnose_against else report(args.attempt)
    print(json.dumps(data, indent=2, allow_nan=False))
