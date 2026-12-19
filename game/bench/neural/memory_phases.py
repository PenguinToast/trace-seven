"""Offline activity for a complete dual Recent or TurnMemory experiment.

From game/: python -B bench/neural/memory_phases.py ATTEMPT
    [--controller ATTEMPT/campaign.log] [--verified ATTEMPT/with-load-e301.json] [--json]

Recheck the receipts, then reopen the same digest-bound logs for their two
iteration clocks per block. Rollout includes credit. Learning includes resident
staging and both PPO passes. Polls are device busy readings, not FLOPs. CPU
cores are shared cgroup deltas between consecutive usable polls. The margin
and unknown startup time preferentially discard short or boundary phases.
"""
import argparse
import json
from math import fsum
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import structure_replicates as structure
from training_phases import joint_load, overlap, width_windows


PHASES = ('rollout', 'ppo')


def phase_windows(root, blocks):
    """Use the verified worker's phase order, accounting for rounded clocks."""
    experiment = structure.read(root / 'experiment.json')
    windows = []
    for step, block in zip(experiment['steps'], blocks, strict=True):
        log = structure.read(root / f"scratch-{step['end']}.json")['log']
        lines = (root / log).read_text('utf8').splitlines()
        records = [json.loads(line) for line in lines if line.startswith('{')]
        windows.extend(width_windows(records, block))
    return windows


def coverage(path, jobs, pieces, expected):
    """Keep adjacent commands contiguous for total coverage, exclude every panel."""
    result = overlap(path, jobs, pieces, PHASES)
    require(result['total'] == expected, 'Different training windows or telemetry')
    # A known phase on one device is useful even if the other is near a
    # phase boundary. Still require both devices to be in training.
    slots = []
    for slot in (0, 1):
        other = [j for j in jobs if j['slot'] != slot]
        phases = {}
        for label in PHASES:
            selected = [p for p in pieces if p['slot'] == slot and p['blocks'][0]['phase'] == label]
            load = joint_load(path, other + selected)
            phases[label] = dict(samples=load['samples'], sampled_s=load['sampled_s'],
                                 gpu=load['gpu'][slot], container=load['container'])
        require(sum(p['samples'] for p in phases.values()) <= expected['samples'],
                'Invalid single-device phase coverage')
        slots.append(phases)
    result['slots'] = slots
    return result


def durations(jobs):
    blocks = [block for job in jobs for block in job['blocks']]
    wall = fsum(b['end'] - b['start'] for b in blocks)
    times = {key: fsum(b[key] for b in blocks) for key in ('rollout_s', 'ppo_s', 'save_s')}
    # These are summed per-device launch envelopes, independent of polling.
    games = sum(b['completed'] for b in blocks)
    choices = sum(b['choices'] for b in blocks)
    return dict(**times, games=games, exercises=sum(b['exercises'] for b in blocks), choices=choices,
                device_s=wall, other_s=wall - fsum(times.values()), choices_per_device_s=choices/wall,
                games_per_device_hour=3600*games/wall)


def report(attempt, controller, verified=None):
    study = structure.STUDIES[attempt.parent.name]
    require(study.key == 'relation_fork' and all(v['mode'] in ('recent', 'turn_memory')
                                                for v in study.variants.values()), 'Expected a memory study')
    data = structure.report(attempt, controller, diagnostics=True)
    data['load'] = structure.training_load(attempt, data)
    if verified is not None:
        # The optional saved report is a cross-check, never a substitute for
        # authenticated trainer logs or a source of input paths.
        require(json.loads(json.dumps(data, allow_nan=False)) == structure.read(verified),
                'Saved sensitivity/load report differs from verified attempt')
    jobs, pieces = [], []
    for slot, trial in enumerate(data['trials']):
        for arm, timing in trial['training'].items():
            name = f"{trial['seed']}-scratch-{arm}"
            root, _, _ = structure.snapshot(attempt, name, data['archives'][name], **study.snapshot_limits)
            blocks = timing['blocks']
            jobs.append(dict(slot=slot, name=name, blocks=blocks))
            for i, span in enumerate(phase_windows(root, blocks)):
                pieces.append(dict(slot=slot, name=f'{name}-{i}', blocks=[span]))
    activity = coverage(attempt / 'load.jsonl', jobs, pieces, data['load']['simultaneous'])
    return dict(queue=data['queue'], launch=data['launch'], attempt=data['attempt'], archives=data['archives'],
                training=durations(jobs), by_job={j['name']: durations([j]) for j in jobs}, **activity)


def display(result):
    train = result['training']
    print(f"{train['games']:,} games including {train['exercises']:,} exercises in "
          f"{train['device_s']:.2f} training device seconds "
          f"({train['games_per_device_hour']:,.0f} games/device-hour, "
          f"{train['choices_per_device_s']:,.0f} fresh choices/device-second)")
    for name in ('rollout_s', 'ppo_s', 'save_s', 'other_s'):
        print(f"{name:10} {train[name]:8.2f} s  {100*train[name]/train['device_s']:.1f}%")
    print('Phase pair          polls  paired s     GPU0     GPU1   shared CPU cores')
    for key, row in [('both training', result['total']), *result['phases'].items()]:
        gpu = [f"{g['util_pct']['mean']:.1f}%" if g['util_pct'] else '-' for g in row['gpu']]
        cpu = row['container']['mean_cpu_cores']
        print(f"{key:18} {row['samples']:6d} {row['sampled_s']:9.2f} {gpu[0]:>8} {gpu[1]:>8}   "
              + ('-' if cpu is None else f'{cpu:.2f}'))
    print('Polls with at least one unclassified phase', result['unclassified'])
    for slot, phases in enumerate(result['slots']):
        for name, row in phases.items():
            util = row['gpu']['util_pct']
            print(f"GPU {slot} {name}, peer training, {row['samples']} polls",
                  f"{util['mean']:.2f}% busy" if util else 'no data')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    parser.add_argument('--verified', type=Path)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    result = report(args.attempt, args.controller or args.attempt / 'campaign.log', args.verified)
    if args.json:
        print(json.dumps(result, allow_nan=False))
    else:
        display(result)
