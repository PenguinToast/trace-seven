"""Verify the local E122 four-arm Scratch snapshots without loading checkpoints.

From game/ run
python -B bench/neural/latent_replicates.py .neural/cloud-latents-e122/attempt-...
    --controller .neural/cloud-board-e116/after7.log [--partial] [--load] [--json]

By default require all 18 terminal receipts. Partial mode reports the complete
prefix of each device's jobs, with contrasts only after their own paired
worker has finished. No ranking or cross-seed summaries on a partial run.
Intervals condition on one trained pair and cluster by development opening.
Games/h uses the two training subprocess envelopes, excluding evaluation.
"""
import argparse
import json
from pathlib import Path, PurePosixPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from context_replicates import (BLOCK, END, START, change, plan, snapshot, terminal_receipts,
                                training, verified_panels, verify_inputs)
from critic_replicates import spread
from curve import difference
from dual_report import digest, require
from fork_curve import checkpoint_config, read
from scale import schedule
from scorecard import SIDES, TRANSFER, paired


PLAN = '206e5159bceb53e0e989df9eee248b1fb2c38b628866492f654b45c2a34aa77e'
LAUNCH = 'bcf163ad4a7a7365f55d3eb13119c0094f03cfb210aa19ecc5efb353a7a79962'
REFERENCE = '8d4b5fbf3e8a15d09e7332958d63c092b83e78cb41f59dfe92bf66533606e0e5'
# Fixed experiment including parent, reference, dispatch hashes, and source.
# Only the worker's Bun location, seed, namespace and expansion vary.
COMMON = '568f1d59444f645c3697033795ddc4fd2b4ef27a852a7038799cdd89f3071d0b'
SEEDS = {'latents-a': 103, 'latents-b': 107}
ARMS = {'base': (8, 0.), 'copy': (16, 0.), 'split': (16, .01), 'wide': (32, .01)}
JOBS = ('scratch-base', 'scratch-copy', 'pair-base-copy', 'scratch-split',
        'pair-base-split', 'pair-copy-split', 'scratch-wide', 'pair-base-wide', 'pair-split-wide')
GROUPS = {'transfer': TRANSFER, **{name: (name,) for name in (*TRANSFER, 'hard')}}
CHECKS = ('Local checks bind job plans, terminal SHA receipts, opaque checkpoint hashes, training logs, '
          'development panels and paired outcomes. The pinned scale worker checks configuration and ancestry. '
          'Only completed paired jobs attest full v2 and optimizer presence for both checkpoints of each arm. '
          'No local model loading or optimizer tensor comparison.')


def receipts(controller, attempt, *, partial):
    slots = {f'{seed}-{job}': i for i, seed in enumerate(SEEDS) for job in JOBS}
    found = terminal_receipts(controller, attempt, 'cloud-latents-e122', LAUNCH, slots)
    require(found, 'No completed Latents jobs in this attempt')
    for seed in SEEDS:
        lane = [f'{seed}-{job}' for job in JOBS]
        done = [name for name in lane if name in found]
        require(done == lane[:len(done)], 'Missing earlier job for ' + seed)
    missing = [name for name in slots if name not in found]
    require(partial or not missing, 'Missing terminal receipts: ' + ', '.join(missing))
    return found, missing


def setting(seed, arm, parent):
    if arm == 'base':
        return None
    tokens, fraction = ARMS[arm]
    return dict(tokens=tokens, fraction=fraction, seed=SEEDS[seed], at=START, parent=parent)


def protocol(experiment, pins, seed, arm):
    fixed = experiment['fixed']
    expected = setting(seed, arm, pins['.neural/long-f/scratch-245760.pt'])
    common = {k: v for k, v in fixed.items() if k not in ('training', 'training_seed', 'runtime', 'latent_fork')}
    steps = list(schedule(END, BLOCK, lane='scratch', at=START, latent_fork=expected))[-2:]
    require(digest(json.dumps(common, sort_keys=True, separators=(',', ':')).encode()) == COMMON
            and fixed['training'] == seed and fixed['training_seed'] == SEEDS[seed]
            and fixed.get('latent_fork') == expected and steps == experiment['steps'],
            'Unexpected Latents protocol or expansion')
    verify_inputs(fixed, pins)
    for step in steps:
        require(checkpoint_config(fixed, step).get('latent_tokens', 8) == ARMS[arm][0],
                'Unexpected post-anchor width')
    return expected


def check_log(records, step, tokens):
    # The 8-query parent already has 69,275,274 steps through the two PPO passes.
    header, metadata = records[:2]
    expected = dict(teacher_free=True, games=step['start'], used_past_style=False,
                    used_past_ice_style=False, belief_mode='shared',
                    progress_schedule=dict(initial=0., fade=253952, start=START),
                    used_progress=False, used_handicap=False)
    if 'latent_fork' in step:
        expected['latent_fork'] = step['latent_fork']
    require(header['parameters'] == 2610307 + 192 * (tokens - 8) and header['prints'] == 613
            and (step['start'] != START or header['prior_choices'] == 69275274)
            and metadata == expected, 'Wrong model size, starting counter or expansion metadata')


def arm_data(attempt, pins, hashes, seed, arm):
    name = f'{seed}-scratch-{arm}'
    root, checkpoints, log = snapshot(attempt, name, hashes[name])
    experiment = read(root / 'experiment.json')
    fork = protocol(experiment, pins, seed, arm)
    extra = ('--latent-fork', json.dumps(fork, sort_keys=True)) if fork else ()
    timing = training(root, checkpoints, log, experiment, arm, baseline='base', source='latents-source', extra=extra)
    for step in experiment['steps']:
        file = read(root / f"scratch-{step['end']}.json")['log']
        check_log([json.loads(s) for s in (root / file).read_text('utf8').splitlines() if s.startswith('{')],
                  step, ARMS[arm][0])
    info = read(root / f'scratch-{START}-dev.json')
    initial = PurePosixPath(info.get('initial_from', ''))
    require(initial.parts[-2:] == (('.neural', seed + '-scratch-base') if fork else ()),
            'Unexpected initial panel source')
    panels = verified_panels(root, experiment['fixed'], checkpoints, REFERENCE)
    return timing, panels


def results(initial, games, seconds):
    require(len(initial) == len(games) == 144 and
            all(len({d.families[i] for d in initial}) == 12 for i in (0, 1)),
            'Incomplete development grid')
    rows = []
    for seat in SIDES:
        for group, rivals in GROUPS.items():
            a, b = (paired(pop, seat, rivals) for pop in (initial, games))
            require(a['family_pairs'] == b['family_pairs'] == 144, 'Repeated deck family pair')
            gain = change(games, initial, seat, rivals)
            rows.append(dict(seat=seat, group=group, games=b['games'], initial=a['wins'], wins=b['wins'],
                             hard_control=b['hard_wins'], pp_per_training_hour=gain['pp'] * 3600 / seconds,
                             **gain))
    return rows


def comparison(saved, parent, seed, left, right, timing, populations):
    before, after = [setting(seed, arm, parent) for arm in (left, right)]
    first = [timing[arm]['rollout_hashes'][0] for arm in (left, right)]
    # BF16 reductions may change when the number of tokens changes. Splitting
    # identical siblings starts after the first gradient, never before rollout.
    same = first[0] == first[1]
    require(same or ARMS[left][0] != ARMS[right][0], 'Copy and Split first rollouts differ')
    worker, rows = [], []
    for seat in SIDES:
        for group, rivals in GROUPS.items():
            a, b, c = [paired(populations[k], seat, rivals) for k in ('initial', left, right)]
            worker.append(dict(end=END, seat=seat, group=group, games=b['games'], initial=a['wins'],
                               baseline=b['wins'], fork=c['wins'], baseline_rate=b['rate'], fork_rate=c['rate'],
                               **difference(populations[right], populations[left], seat, rivals)))
            rows.append(dict(seat=seat, group=group, games=b['games'], baseline=b['wins'], fork=c['wins'],
                             **change(populations[right], populations[left], seat, rivals)))
    evidence = dict(treatment='latent_fork', before=before, after=after, initial_rollouts=first,
                    same_initial_rollout=same, rows=worker)
    require(saved == dict(start=START, deals=144, lanes=dict(scratch=evidence)),
            'Paired worker result disagrees with recorded games')
    return dict(baseline=left, fork=right, same_initial_rollout=same, rows=rows)


def trial(attempt, pins, hashes, seed):
    timing, populations, arms, pairs = {}, {}, {}, {}
    parent = pins['.neural/long-f/scratch-245760.pt']
    for job in JOBS:
        name = f'{seed}-{job}'
        if name not in hashes:
            break
        if job.startswith('pair-'):
            _, left, right = job.split('-')
            _, _, log = snapshot(attempt, name, hashes[name])
            pairs[job] = comparison(json.loads(log), parent, seed, left, right, timing, populations)
            continue
        arm = job.removeprefix('scratch-')
        t, (start, end) = arm_data(attempt, pins, hashes, seed, arm)
        if arm == 'base':
            baseline = start
            populations['initial'] = start[2]
        else:
            require(start[:2] == baseline[:2] and t['assignments'] == timing['base']['assignments'],
                    'Unmatched initial games, controls or training assignments')
        if arm == 'split':
            require(t['rollout_hashes'][0] == timing['copy']['rollout_hashes'][0],
                    'Copy and Split first rollouts differ')
        timing[arm], populations[arm] = t, end[2]
        arms[arm] = results(start[2], end[2], t['wall_s'])
    return dict(seed=seed, training_seed=SEEDS[seed], training=timing, arms=arms, pairs=pairs,
                caps={k: sum(len(d.capped) for d in games) for k, games in populations.items()})


def report(attempt, controller, *, partial=False):
    pins = plan(attempt.parent, pin=PLAN)
    hashes, missing = receipts(controller, attempt, partial=partial)
    trials = [trial(attempt, pins, hashes, seed) for seed in SEEDS if seed + '-scratch-base' in hashes]
    if len(trials) == 2:
        a, b = [t['training']['base'] for t in trials]
        require(a['rollout_hashes'][0] != b['rollout_hashes'][0]
                and set(a['assignments']).isdisjoint(b['assignments']), 'Reused training seed or assignments')
    data = dict(attempt=attempt.name, archives=hashes, complete=not missing, pending=missing, checks=CHECKS,
                parent=pins['.neural/long-f/scratch-245760.pt'], rival=pins['.neural/long-d/imitation-049152.pt'],
                trials=trials)
    if not missing:
        data['contrasts'] = {
            key: [dict(seat=x['seat'], group=x['group'], pp=spread([x['pp'], y['pp']]))
                  for x, y in zip(*(t['pairs'][key]['rows'] for t in trials), strict=True)]
            for key in trials[0]['pairs']}
    return data


def training_load(attempt, data):
    """Only combine verified remote training windows from the same dual attempt."""
    from critic_throughput import joint_load, slot_load

    lanes = read(attempt.parent / 'lanes.json')
    require(data['complete'] and data['attempt'] == attempt.name and len(data['trials']) == len(lanes) == 2
            and set(data['archives']) == {name for lane in lanes for name in lane},
            'Training load requires both completed lanes from this attempt')
    jobs, by_arm = [], {}
    for slot, (t, lane) in enumerate(zip(data['trials'], lanes)):
        names = [f"{t['seed']}-scratch-{k}" for k in t['training']]
        require(names == [n for n in lane if '-scratch-' in n], 'Mismatched device assignment')
        previous = 0
        for name, (arm, v) in zip(names, t['training'].items()):
            blocks = v['blocks']
            for b in blocks:
                require(previous <= b['start'] < b['end'], 'Overlapping training windows on a single GPU')
                previous = b['end']
            j = dict(slot=slot, name=name, blocks=blocks)
            jobs.append(j)
            by_arm.setdefault(arm, []).append(j)
    path = attempt / 'load.jsonl'
    require(all(len(pair) == 2 for pair in by_arm.values()), 'Different arm sets across devices')
    total = joint_load(path, jobs)
    require(total['sampled_s'] > 0, 'Missing simultaneous training samples')
    return dict(simultaneous=total, by_slot=[slot_load(path, jobs, i) for i in range(2)],
                same_arm={arm: joint_load(path, pair) for arm, pair in by_arm.items()})


def display(data, as_json):
    if as_json:
        print(json.dumps(data, allow_nan=False))
        return
    if 'load' in data:
        stats = data['load']['simultaneous']
        print('Full training windows by slot, polls and mean GPU busy percentages',
              [(v['samples'], round(v['gpu']['util_pct']['mean'], 1)) for v in data['load']['by_slot']])
        print('Joint training polls', stats['samples'], 'mean GPU busy percentages',
              [round(g['util_pct']['mean'], 1) for g in stats['gpu']],
              'mean CPU cores', stats['container']['mean_cpu_cores'])
    print(CHECKS)
    print('Complete' if data['complete'] else f"Partial, {len(data['pending'])} jobs pending. No selection.")
    for t in data['trials']:
        print(t['seed'], t['training_seed'], 'caps', t['caps'])
        for arm, elapsed in t['training'].items():
            print(arm, f"{elapsed['games_per_hour']:.0f} games/h including startup, "
                  f"{elapsed['trainer_games_per_hour']:.0f} trainer games/h")
        print('seat rival games initial', *t['arms'], 'then fork minus baseline pp [paired 95%]')
        for i, first in enumerate(t['arms']['base']):
            print(first['seat'], first['group'], first['games'], first['initial'],
                  *(rows[i]['wins'] for rows in t['arms'].values()))
            for pair in t['pairs'].values():
                r = pair['rows'][i]
                ci = r['paired95_pp']
                bounds = f'[{ci[0]:+.1f}, {ci[1]:+.1f}]' if ci else 'inconclusive'
                print(f"  {pair['fork']}-{pair['baseline']} {r['pp']:+.1f} {bounds}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path, required=True)
    parser.add_argument('--partial', action='store_true', help='Verify completed prefixes during a live experiment')
    parser.add_argument('--json', action='store_true')
    parser.add_argument('--load', action='store_true', help='Intersect both training clocks with local GPU samples')
    args = parser.parse_args()
    if args.load and args.partial:
        parser.error('Load summaries require complete results')
    data = report(args.attempt, args.controller, partial=args.partial)
    if args.load:
        data['load'] = training_load(args.attempt, data)
    display(data, args.json)


if __name__ == '__main__':
    main()
