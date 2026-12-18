"""Check each Recent pair's first 1,024 games as soon as a committed block is backed up.

Run from game/ with the attempt directory and --controller PATH. Uses the
latest operator receipt per arm. A backup may be atomically superseded during
verification; retry on a digest mismatch. Never opens a live training log.
Exit 0 requires both pairs to match. Pending pairs have a null result and
exit 2. Equality covers the recorded learner rows and game results. Logits,
hidden states and model updates are outside the rollout digest.
For final panels, paired scores and wall time use structure_replicates.py.
"""
import argparse
import json
import math
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from context_replicates import BLOCK, check_launch, snapshot
from controller_log import launches
from dual_report import require
from fork_curve import read, rollouts
from scale import assignments, stats
import structure_replicates as structure


QUEUES = ('cloud-recent-e168b', 'cloud-recent-e222', structure.LONG_RECENT)
ARMS = ('base', 'recent')


def study_for(attempt):
    name = attempt.parent.name
    require(name in QUEUES, 'Expected a pinned Recent plan')
    return structure.STUDIES[name]


def receipts(attempt, controller):
    """A later receipt replaces an earlier backup, never a terminal."""
    study = study_for(attempt)
    slots = {f'{seed}-scratch-{arm}': i for i, seed in enumerate(study.seeds) for arm in ARMS}
    active = pinned = False
    seen, found = set(), {}
    for line in launches(controller):
        fields = line.split()
        if line.startswith('dual plan '):
            active = False
            pinned = fields == ['dual', 'plan', attempt.parent.name, study.launch]
        elif line.startswith('attempt '):
            active = re.split(r'[/\\]', line.strip())[-1] == attempt.name
            require(not active or pinned, 'Wrong launch for Recent attempt')
        elif active and fields:
            for device, name in re.findall(r'device (\d+) (\S+)', line):
                if name in slots:
                    require(str(slots[name]) == device, 'Wrong Recent device slot')
                    if name.endswith('-recent'):
                        require(name.removesuffix('recent') + 'base' in seen, 'Missing prior base launch')
                    seen.add(name)
            name = fields[0]
            if name not in slots:
                continue
            terminal = fields[1:2] == ['completed']
            require(name in seen and ((terminal and len(fields) == 6)
                    or (fields[1:3] == ['backed', 'up'] and len(fields) == 7)), 'Invalid Recent receipt')
            step, blocks, sha, timestamp = fields[-4:]
            prior = found.get(name)
            require(int(step) > 0 and int(blocks) in ((study.blocks,) if terminal else range(1, study.blocks+1))
                    and re.fullmatch('[a-f0-9]{64}', sha) and math.isfinite(float(timestamp))
                    and (not prior or (not prior['terminal'] and int(step) > prior['step']
                                       and int(blocks) >= prior['blocks'])), 'Invalid Recent snapshot sequence')
            found[name] = dict(terminal=terminal, step=int(step), blocks=int(blocks), sha256=sha)
    # A lane starts its next job after the base snapshot freezes. Independent
    # uploads can finish in either order. Require the base terminal receipt
    # before using its fork, even if the fork uploaded first.
    for name in found:
        if name.endswith('-recent'):
            require(found.get(name.removesuffix('recent') + 'base', {}).get('terminal'),
                    'Missing terminal base receipt')
    require(found, 'No backed up or completed Recent blocks in this attempt')
    return found


def first(attempt, pins, seed, arm, receipt):
    name = f'{seed}-scratch-{arm}'
    study = study_for(attempt)
    root, checkpoints, log = snapshot(attempt, name, receipt['sha256'], **study.snapshot_limits)
    experiment = read(root / 'experiment.json')
    fork = structure.protocol(study, pins, seed, arm, experiment)
    fixed, step = experiment['fixed'], experiment['steps'][0]
    expected = [str(root.name / f"scratch-{s['end']}.pt") for s in experiment['steps'][:receipt['blocks']]]
    require(set(checkpoints) == set(expected), 'Wrong checkpoint population')
    row = read(root / f"scratch-{step['end']}.json")
    flags = ('--relation-fork', json.dumps(fork[study.key], sort_keys=True)) if fork else ()
    # A snapshot may include a log for a subsequent unfinished block. Use
    # only the launch and training data bound to the first promoted marker.
    commands = (json.loads(s) for s in log.splitlines() if s.startswith('{'))
    launch = next((r for r in commands if 'command' in r and r['command'][3].endswith('/train.py')), None)
    require(launch, 'Missing first training launch')
    check_launch(launch, fixed, step, arm, row['log'], source='recent-source', extra=flags)
    lines = (root / row['log']).read_text('utf8').splitlines()
    records = [json.loads(s) for s in lines if s.startswith('{')]
    structure.check_log(records, step, study.parameters if fork else 2610307, fork)
    gpu = records[0]['device']
    require(isinstance(gpu, str) and gpu and gpu != 'cpu', 'Expected a GPU rollout')
    require(row == dict(stats(lines, gae=.8), **step, log=row['log'], sha256=checkpoints[expected[0]],
                        past_sha256=fixed['anchor']['past']['scratch'])
            and row['assignments'] == assignments(fixed, step)
            and row['scheduled'] == BLOCK and row['incomplete'] == 0, 'Incorrect first block')
    hashes = rollouts(root, dict(fixed=fixed, steps=[step]), 'scratch', verify_context=True)
    events = [r for r in records if 'rollout_sha256' in r or 'ordinary_finishes' in r]
    require(len(events) == 4 and all(
        events[2*i].get('rollout_sha256') == hashes[i] and events[2*i+1].get('iteration') == i+1
        and events[2*i+1]['completed'] == events[2*i+1]['scheduled'] == fixed['games']
        for i in range(2)), 'Missing or reordered rollout evidence')
    deal = events[1]
    # These two summaries can flag value drift even on identical trajectories.
    # They are rounded to six decimals and do not attest individual predictions.
    seats = {'corp', 'runner'}
    rms = deal['advantage_rms']
    brier = {s: values['brier'] for s, values in deal['ordinary_stats'].items()}
    require(set(rms) == set(brier) == set(deal['learner']) == seats and
            all(math.isfinite(rms[s]) and rms[s] >= 0 and 0 <= brier[s] <= 1 for s in seats),
            'Invalid first rollout seat summaries')
    return dict(receipt=receipt, gpu=gpu, assignment=deal['schedule'], games=deal['completed'],
                learner=deal['learner'], rollout_sha256=hashes[0], advantage_rms=rms, ordinary_brier=brier)


def report(attempt, controller):
    study = study_for(attempt)
    pins = structure.plan(attempt.parent, pin=study.manifest)
    hashes = receipts(attempt, controller)
    pairs, seen = {}, set()
    for seed, training_seed in study.seeds.items():
        arms = {}
        for arm in ARMS:
            receipt = hashes.get(f'{seed}-scratch-{arm}')
            if receipt:
                arms[arm] = first(attempt, pins, seed, arm, receipt)
        match = None
        if arms:
            base = arms['base']
            require(base['rollout_sha256'] not in seen, 'Reused rollout across seeds')
            seen.add(base['rollout_sha256'])
            if 'recent' in arms:
                other = arms['recent']
                require(all(base[k] == other[k] for k in ('gpu', 'assignment', 'games')),
                        'Mismatched device, first assignment or game count')
                match = base['rollout_sha256'] == other['rollout_sha256']
                require(not match or base['learner'] == other['learner'], 'Inconsistent seat counts')
        pairs[seed] = dict(training_seed=training_seed, arms=arms, first_rollout_equal=match)
    return dict(attempt=attempt.name, parent=pins[structure.PARENT], pairs=pairs)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', required=True, type=Path)
    args = parser.parse_args()
    data = report(args.attempt, args.controller)
    print(json.dumps(data, indent=2))
    if any(r['first_rollout_equal'] is False for r in data['pairs'].values()):
        sys.exit('Recent initial rollout mismatch')
    if any(r['first_rollout_equal'] is None for r in data['pairs'].values()):
        sys.exit(2)
