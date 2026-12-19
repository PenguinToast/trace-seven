"""Verify continuous E149, E181 or E219 Scratch runs or the E367 native critic study.

From game/:
  python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e149 --preflight
  python -B bench/neural/horizon_replicates.py .neural/cloud-horizon-e149/attempt-... --controller LOG [--partial] [--json]
Use cloud-horizon-e181 for seeds C and D, cloud-horizon-e219 for E and F. Each queue has its own launch,
manifest, lane order and training seeds, with identical frozen inputs.

For E367 use cloud-horizon-e367/attempt-... --controller LOG --json. Require
both terminal receipts. Opening behavior is the ordinary unweighted digest.
The actual weighted hashes and Runner target counts come from the pinned
worker. The returns are not saved individually. Paired intervals are within
each seed. The range across seeds is descriptive. Only endpoint gains have
training-hour denominators, excluding evaluation and archive transfers.

For the older continuous trajectories:
Each point is paired with that seed's own evaluation of the shared parent.
In JSON, adjacent rows additionally compare each point with the immediately
preceding panel and use only that interval's training seconds. Families
describe the cumulative change from the parent in each seat against Hard and
the three transfer rivals, by own and opposing deck family.
Intervals cluster by opening. The three or five panels reuse the same 144 deals, so
their estimates are correlated. No model selection or pooling across seeds.
The worker loads models. This reader only hashes bytes and checks logs, job
settings and outcomes. Each training clock runs until the next subprocess
launch, including startup and bookkeeping but excluding interleaved panels.
Inclusive time runs from the initial panel launch through each panel, ending
at the next training launch or the final worker summary's archived timestamp.
The first training launch to final panel launch includes only intermediate
panels in addition to training.
Missing terminal timing stays null. A restart that lost earlier launches
cannot establish a continuous trajectory, even with --partial.
"""
import argparse
import json
import math
from pathlib import Path, PurePosixPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import snapshot_delta as archive
from context_replicates import (BLOCK, START, check_launch, plan, snapshot, terminal_receipts,
                                verify_inputs)
from critic_throughput import _block
from curve import difference, family_effects
from dual_report import require
from fork_curve import panel, read, rollouts
from latent_replicates import GROUPS, check_log, results
from scale import arguments, assignments, schedule, stats
from scorecard import SIDES, evaluate, paired


QUEUE = 'cloud-horizon-e149'
LAUNCH = 'bade3d071d5e540fe346fe308f9636e3fc3d8890e115cbf575b0f2ae05d372c8'
PLAN = '4cac5c452164ad98f7e7c81e02a06bd682d25a785793fc4f17064934b8ab5adf'
REFERENCE = '1cafec5f943f433d6c4a35e613bca7f97868f9083e94f3ef54825b90a2fc1b67'
SOURCE = '64b7b129465c2a86b1f4e50cc25d7d67d733295bf204aab656879e9239422197'
SEEDS = {'horizon-a': 163, 'horizon-b': 167}
LONG_QUEUE = 'cloud-horizon-e219'
QUEUES = {
    LONG_QUEUE: ('85a1b722a25a9ec4389f8f7898d056ad3103d2e3c2e30a9b3fac1f62ff099183',
                 'ce12173a9eba42dc996b926afb2fb31beb91346661d5d92b016e00ef95729043',
                 {'horizon-e': 307, 'horizon-f': 311}),
    QUEUE: (LAUNCH, PLAN, SEEDS),
    'cloud-horizon-e181': ('a4f2f67edb09142df74c9bd7de9f0740e7c57f7922c8fbb16f5ce81f84d21b73',
                           '06683127f03e38809b0747035b20081a90534b61096338de10e4420240779f3e',
                           {'horizon-c': 227, 'horizon-d': 229}),
}
TRAINING_SEEDS = {seed: number for _, _, seeds in QUEUES.values() for seed, number in seeds.items()}
END = 262144
PANELS = tuple(range(START, END + 1, 4096))
PARENT = PurePosixPath('.neural/long-f')
RIVAL = '.neural/long-d/imitation-049152.pt'
NATIVE_QUEUE = 'cloud-horizon-e367'


def boundaries(seed):
    if seed in QUEUES[LONG_QUEUE][2]:
        return (START, START + 16384, START + 32768)
    return PANELS


def recipe(pins, seed):
    points = boundaries(seed)
    cadence = points[1] - START
    anchor = dict(games=START, parent=pins[str(PARENT / 'experiment.json')], dispatch={},
                  source='9f8ee004b2fd377d7fdd41e08a19482de1cbf1b7b1252004a16e704aa6ae690e')
    for kind, n in [('models', START), ('past', START - BLOCK)]:
        prefix = f'{PARENT}/scratch-{n}'
        anchor[kind] = dict(scratch=pins[prefix + '.pt'])
        anchor['dispatch'][kind] = dict(scratch=pins[prefix + '.dispatch.jsonl'])
    fixed = dict(source=SOURCE, imitation=pins['.neural/study/imit-v2.pt'], rival=pins[RIVAL],
                 config=dict(width=192, depth=3, mechanics=True), lane='scratch', anchor=anchor,
                 games=1024, workers=16, parallel=1024, evaluation=144,
                 groups=1, batch=1024, temperature=.6, runtime=dict(sha256=pins['bun'], version='1.4.4'),
                 training=seed, training_seed=TRAINING_SEEDS[seed], binary=True, bf16=True, bucket=True,
                 cuda_graphs=True, headless=True, persistent=True, progress=0., fade=8192,
                 ordinary_beliefs=True, deterministic=True, resident=True, registration_prefix=True)
    # The frozen learner omits this key at its default 16,384-game cadence.
    if cadence != 16384:
        fixed['eval_every'] = cadence
    verify_inputs(fixed, pins)
    steps = [s for s in schedule(points[-1], BLOCK, lane='scratch', at=START, eval_every=cadence)
             if s['start'] >= START]
    require(len(steps) == (points[-1] - START) // BLOCK
            and tuple(s['end'] for s in steps if s['evaluate']) == points[1:]
            and all(s['past'] == s['start'] - BLOCK for s in steps), 'Unexpected training or panel schedule')
    return dict(fixed=fixed, steps=steps)


def frozen(root):
    require(root.name in QUEUES, 'Unknown Horizon queue')
    launch, pin, seeds = QUEUES[root.name]
    pins = plan(root, pin=pin)
    jobs = read(root / 'jobs.json')['jobs']
    names = [s + '-scratch-base' for s in seeds]
    require([job['name'] for job in jobs] == names and read(root / 'lanes.json') == [[s] for s in names],
            'Unexpected Horizon jobs or lane order')
    for job, (seed, number) in zip(jobs, seeds.items(), strict=True):
        args = arguments(job['args'][1:])
        points = boundaries(seed)
        require(args.lane == 'scratch' and args.at == START and args.total == points[-1] and args.block == BLOCK
                and args.games == 1024 and args.deals == seed and args.training_seed == number
                and args.eval_every == points[1] - START and args.eval_games == 144, 'Unexpected Horizon job')
    return launch, seeds, pins


def preflight(root):
    if root.name == NATIVE_QUEUE:
        import heads_replicates as heads
        from horizon_inputs import ORIGINS, PAST, REFERENCES, SCRATCH
        from horizon_spec import HORIZON, HORIZON_REGISTRATIONS, HORIZON_WORKLOADS
        jobs, pins = heads.plan(root, study=HORIZON)
        require([j['name'] for j in jobs] == list(HORIZON.seeds) and pins.get(SCRATCH) == ORIGINS[SCRATCH],
                'Wrong native Horizon jobs or training parent')
        return dict(launch=HORIZON.launch, simulator=pins[HORIZON.exe], seeds=HORIZON.seeds,
                    training_parent=pins[SCRATCH],
                    evaluation_references=dict(full=pins[REFERENCES[SCRATCH]], past=pins[REFERENCES[PAST]]),
                    arms=HORIZON.arms, expected_workloads=HORIZON_WORKLOADS,
                    registrations=HORIZON_REGISTRATIONS, rounds=HORIZON.rounds)
    launch, seeds, pins = frozen(root)
    lanes = {}
    for seed in seeds:
        p = recipe(pins, seed)
        lanes[seed] = [h for step in p['steps'] for h in assignments(p['fixed'], step)]
    points = boundaries(next(iter(seeds)))
    per_seed = (points[-1] - START) // 1024
    require(all(len(lane) == per_seed for lane in lanes.values())
            and len({h for lane in lanes.values() for h in lane}) == 2 * per_seed, 'Missing or repeated assignments')
    return dict(launch=launch, assignments=lanes, panels=points, rival=pins[RIVAL],
                parent=pins[str(PARENT / f'scratch-{START}.pt')])


def timeline(log, points=PANELS):
    commands = [json.loads(s) for s in log.splitlines() if s.startswith('{')]
    runs = [r for r in commands if 'command' in r]
    stride = 1 + (points[1] - START) // BLOCK
    expected = (['panel.py'] + ['train.py'] * (stride - 1)) * (len(points) - 1) + ['panel.py']
    require([PurePosixPath(r['command'][3]).name for r in runs] == expected
            and all(math.isfinite(r['time']) and r['time'] > 0 for r in runs)
            and all(a['time'] < b['time'] for a, b in zip(runs, runs[1:])),
            'Missing, restarted or out-of-order Horizon launches')
    return runs[::stride], [(r, n['time']) for i, (r, n) in enumerate(zip(runs, runs[1:])) if i % stride]


def terminal_time(path, name, sha, log, overview, launched):
    """Only the scale log's last write can timestamp the final panel."""
    last = log.splitlines()[-1]
    if not last.startswith('{') or json.loads(last) != overview:
        return None
    # queue_pack puts the log first. Rebind the header to the receipt without
    # retaining a second copy of the checkpoints or using local file times.
    with archive._input(path, stamp=dict(size=path.stat().st_size, sha256=sha)) as stream:
        member, _ = archive._header(stream, archive._read(stream, 512))
    if (member.name == f'reports/{name}.log' and math.isfinite(member.mtime)
            and member.mtime > launched):
        return member.mtime
    return None


def training(root, checkpoints, experiment, runs, directory):
    fixed = experiment['fixed']
    opponents = {START - BLOCK: fixed['anchor']['past']['scratch'], START: fixed['anchor']['models']['scratch']}
    blocks = []
    for step, (launch, end_time) in zip(experiment['steps'], runs, strict=True):
        n = step['end']
        record = read(root / f'scratch-{n}.json')
        require(PurePosixPath(launch['log']).parent == directory, 'Wrong worker directory')
        check_launch(launch, fixed, step, 'base', record['log'], source='horizon-source',
                     past_root=PARENT if step['past'] <= START else directory)
        lines = (root / record['log']).read_text('utf8').splitlines()
        logs = [json.loads(s) for s in lines if s.startswith('{')]
        check_log(logs, step, 8)
        sha = checkpoints[str(root.name / f'scratch-{n}.pt')]
        require(record == dict(stats(lines, gae=.8), **step, log=record['log'], sha256=sha,
                               past_sha256=opponents[step['past']])
                and record['assignments'] == assignments(fixed, step) and record['incomplete'] == 0
                and record['scheduled'] == BLOCK and math.isfinite(record['max_kl'])
                and sha != fixed['rival'] and sha not in opponents.values(),
                'Unmatched log, schedule, checkpoint or frozen opponent')
        block = _block(logs, record, launch['time'], end_time, fixed['games'])
        if blocks:
            require(block['prior_choices'] == blocks[-1]['prior_choices'] + 2 * blocks[-1]['choices'],
                    'Discontinuous learner choice counter')
        blocks.append(block)
        opponents[n] = sha
    wall = sum(b['end'] - b['start'] for b in blocks)
    games = experiment['steps'][-1]['end'] - START
    return dict(games=games, wall_s=wall, games_per_hour=games*3600/wall,
                trainer_s=sum(b['seconds'] for b in blocks), choices=sum(b['choices'] for b in blocks),
                blocks=blocks, checkpoints=checkpoints,
                rollout_hashes=rollouts(root, experiment, 'scratch', verify_context=True))


def measurement(root, directory, launch, fixed, n, checkpoint):
    info = read(root / f'scratch-{n}-dev.json')
    target = directory / info['report']
    workspace = directory.parent.parent
    weights = (PARENT if n == START else directory) / f'scratch-{n}.pt'
    flags = (f'--checkpoint {weights} --past {workspace / RIVAL} --games 144 '
             f"--deals {fixed['training']}-development --workers 16 --parallel 1024 --sample --selective "
             '--profile --runtime bun --groups 1 --binary --headless --deterministic --temperature 0.6 '
             f"--control-cache .neural/{fixed['training']}-controls").split()
    script = directory.parent / 'horizon-source/bench/neural/panel.py'
    require('initial_from' not in info and launch['log'] == str(target.with_suffix('.log'))
            and launch['command'][1:] == ['-B', '-u', str(script), str(target), *flags],
            'Unexpected panel command or reused initial panel')
    folder, rows, field, games = panel(root, fixed, 'scratch', n, checkpoint)
    settings = field[0]
    require(settings['reference'] == REFERENCE and settings['runtime'] == 'bun'
            and settings['max_steps'] == 3000 and not settings.get('profiles')
            and read(folder / 'report.json') == evaluate(rows, games=144, details=True),
            'Development protocol or recomputed report changed')
    return field, games


def halves_report(panels, clocks, stop=END):
    """Re-pair the raw outcomes at the midpoint, keeping rivals on one opening together."""
    mid = (START + stop) // 2
    for start, end in ((START, mid), (mid, stop), (START, stop)):
        previous, current = panels[start], panels[end]
        seconds = clocks[end] - clocks[start]
        require(seconds > 0 and len(current) == len(previous) == 144, 'Incomplete Horizon interval')
        for seat in SIDES:
            for group, rivals in (('without_past', ('medium', 'guarded')), ('hard', ('hard',))):
                delta = difference(current, previous, seat, rivals)
                families = family_effects(current, previous, seat, rivals)
                bounds = [x*100 for axis in families.values() for x in axis['leave_one_out']]
                yield dict(start=start, end=end, seat=seat, group=group, games=len(current)*len(rivals),
                           initial=paired(previous, seat, rivals)['wins'], wins=paired(current, seat, rivals)['wins'],
                           pp=100*delta['delta'], paired95_pp=[100*x for x in delta['paired95']]
                           if delta['paired95'] else None, omit_family_pp=[min(bounds), max(bounds)],
                           training_s=seconds, pp_per_training_hour=delta['delta']*360000/seconds)


def trial(attempt, seed, sha, pins, *, halves=False):
    name = seed + '-scratch-base'
    points = boundaries(seed)
    stop = points[-1]
    blocks = (stop - START) // BLOCK
    root, checkpoints, log = snapshot(attempt, name, sha, max_checkpoints=blocks,
                                      max_mib=48 * blocks, metrics_mib=96)
    require(len(checkpoints) == blocks, 'Incomplete Horizon checkpoint chain')
    experiment = recipe(pins, seed)
    actual = read(root / 'experiment.json')
    exe = actual['fixed']['runtime']['executable']
    fixed = experiment['fixed']
    fixed['runtime']['executable'] = exe
    require(PurePosixPath(exe).name == 'bun'
            and json.dumps(actual, sort_keys=True) == json.dumps(experiment, sort_keys=True),
            'Unexpected parent, source, settings or schedule')
    panels, runs = timeline(log, points)
    directory = PurePosixPath(panels[0]['log']).parent
    require(directory.is_absolute() and directory.parts[-2:] == ('.neural', name), 'Wrong trial path')
    timing = training(root, checkpoints, experiment, runs, directory)
    curve = []
    openings = {}
    previous = None
    for i, (n, launch) in enumerate(zip(points, panels, strict=True)):
        checkpoint = checkpoints[str(root.name / f'scratch-{n}.pt')] if i else fixed['anchor']['models']['scratch']
        field, games = measurement(root, directory, launch, fixed, n, checkpoint)
        if halves and n in (START, (START + stop) // 2, stop):
            openings[n] = games
        if not i:
            reference, initial = field, games
        require(field == reference, 'Changed development field, controls or lineup')
        completed = (n - START) // BLOCK
        wall = sum(b['end'] - b['start'] for b in timing['blocks'][:completed])
        rows = results(initial, games, wall) if i else []
        if not i:
            for seat in SIDES:
                for group, rivals in GROUPS.items():
                    a = paired(games, seat, rivals)
                    rows.append(dict(seat=seat, group=group, games=a['games'], wins=a['wins'], initial=a['wins'],
                                     hard_control=a['hard_wins'], pp=0., paired95_pp=None, pp_per_training_hour=None))
        finish = runs[completed][0]['time'] if n != stop else terminal_time(
            attempt / (name + '.tar.gz'), name, sha, log, read(root / f'scratch-{stop}-dev.json'), launch['time'])
        inclusive = finish - panels[0]['time'] if finish is not None else None
        # Recompute paired differences on the openings. Subtracting two
        # parent-relative confidence intervals would discard covariance.
        adjacent = None
        families = {}
        if previous is not None:
            seconds = wall - curve[-1]['training_s']
            require(seconds > 0, 'Missing training time between panels')
            adjacent = dict(start=curve[-1]['end'], training_s=seconds, rows=results(previous, games, seconds))
            families = {seat: {group: family_effects(games, initial, seat, GROUPS[group])
                               for group in ('transfer', 'hard')} for seat in SIDES}
        curve.append(dict(end=n, training_s=wall, inclusive_s=inclusive,
                          capped=sum(len(d.capped) for d in games), rows=rows,
                          adjacent=adjacent, families=families))
        previous = games
    timing['with_intermediate_panels_s'] = panels[-1]['time'] - timing['blocks'][0]['start']
    timing['inclusive_s'] = curve[-1]['inclusive_s']
    timing['inclusive_games_per_hour'] = (timing['games'] * 3600 / timing['inclusive_s']
                                          if timing['inclusive_s'] is not None else None)
    result = dict(seed=seed, training_seed=fixed['training_seed'], training=timing, curve=curve)
    if halves:
        result['halves'] = list(halves_report(openings, {p['end']: p['training_s'] for p in curve}, stop))
    return result


def critic_coverage(runs, openings):
    """Compare only the common opening. Separate PPO policies may diverge thereafter."""
    from horizon_spec import HORIZON
    require(runs.keys() == openings.keys() == HORIZON.arms.keys()
            and all(value == openings['control'] for value in openings.values()),
            'Unmatched opening rollout, repairs, schedule or unweighted behavior')
    first = {}
    for arm, stats in runs.items():
        passes = stats['coverage']
        critics = stats['runner_critic']
        require(len(passes) == 2 * len(critics) == 2 * HORIZON.rounds
                and stats['games'] == 432 * HORIZON.rounds
                and all(p['receipt'] is None for p in passes)
                and passes[::2] == passes[1::2]
                and sum(p['choices'] for p in passes) == 2 * stats['decisions'],
                'Expected two complete PPO passes per accepted round')
        steps = sum(p['steps'] for p in passes)
        stats['ppo_work'] = dict(steps=steps, choices=2 * stats['decisions'], population_steps=steps,
                                 population_choices=2 * stats['decisions'], step_fraction=1., choice_fraction=1.)
        stats['runner_targets'] = {k: sum(r[k] for r in critics) for k in ('rows', 'decisions', 'changed')}
        first[arm] = critics[0]
    require(len({(r['rows'], r['decisions']) for r in first.values()}) == 1
            and first['control']['changed'] == 0
            and first['longer']['changed'] == first['scaled']['changed'] > 0
            and all(r['baseline_behavior_sha256'] == openings['control']['behavior'] for r in first.values())
            and len({r['behavior_sha256'] for r in first.values()} | {openings['control']['behavior']}) == 4,
            'Inconsistent opening Runner population, targets or weighted credit')


def report(attempt, controller, *, partial=False, halves=False, load=False):
    if attempt.parent.name == NATIVE_QUEUE:
        import sample_replicates
        from horizon_inputs import ORIGINS, SCRATCH
        from horizon_spec import HORIZON, HORIZON_REGISTRATIONS
        require(not partial and not halves, 'Native Horizon requires complete receipts and both panels')
        data = sample_replicates.report(attempt, controller, protocol=HORIZON,
                                       registrations=HORIZON_REGISTRATIONS, check=critic_coverage, load=load)
        first = data['repeats'][0]
        return dict(data, training_parent=ORIGINS[SCRATCH],
                    evaluation_references=dict(full=first['checkpoints']['full'], past=first['past']))
    launch, seeds, pins = frozen(attempt.parent)
    slots = {s + '-scratch-base': i for i, s in enumerate(seeds)}
    blocks = (boundaries(next(iter(seeds)))[-1] - START) // BLOCK
    hashes = terminal_receipts(controller, attempt, attempt.parent.name, launch, slots, training_marks=(blocks,))
    require(hashes and (partial or hashes.keys() == slots.keys()), 'Missing terminal Horizon receipts')
    trials = [trial(attempt, seed, hashes[seed + '-scratch-base'], pins, halves=halves)
              for seed in seeds if seed + '-scratch-base' in hashes]
    if len(trials) == 2:
        require(trials[0]['training']['rollout_hashes'][0] != trials[1]['training']['rollout_hashes'][0],
                'Repeated initial rollout between seeds')
    return dict(attempt=attempt.name, launch=launch, parent=pins[str(PARENT / f'scratch-{START}.pt')],
                rival=pins[RIVAL], archives=hashes, complete=len(trials) == 2, trials=trials)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('path', type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--controller', type=Path)
    mode.add_argument('--preflight', action='store_true')
    parser.add_argument('--partial', action='store_true')
    parser.add_argument('--json', action='store_true')
    parser.add_argument('--halves', action='store_true',
                        help='Recompute paired early, late and overall gains without Past, and against Hard')
    parser.add_argument('--load', action='store_true', help='Attribute interior E367 GPU polls by phase')
    args = parser.parse_args()
    if args.load and (args.preflight or not args.json or args.path.parent.name != NATIVE_QUEUE):
        parser.error('Use --load with --json and E367 terminal receipts')
    if args.halves and (not args.json or args.preflight):
        parser.error('Use --halves with --json and terminal receipts')
    if args.preflight:
        print(json.dumps(preflight(args.path), allow_nan=False))
        return
    data = report(args.path, args.controller, partial=args.partial, halves=args.halves, load=args.load)
    if args.json:
        print(json.dumps(data, allow_nan=False))
        return
    if args.path.parent.name == NATIVE_QUEUE:
        from sample_replicates import show
        show(data)
        return
    print('Complete' if data['complete'] else 'Partial. Completed trajectories only.')
    for t in data['trials']:
        timing = t['training']
        rate = timing['inclusive_games_per_hour']
        speed = f'{rate:.0f}' if rate is not None else 'unavailable'
        print(t['seed'], f"{timing['games_per_hour']:.0f} games/h excluding panels, {speed} including panels")
        print(f"{timing['with_intermediate_panels_s']:.1f}s including intermediate panels only")
        print('games  train_s  inclusive_s  seat  rival  parent  wins  games  pp [paired 95%]')
        for p in t['curve']:
            elapsed = round(p['inclusive_s'], 1) if p['inclusive_s'] is not None else 'unavailable'
            for r in p['rows']:
                ci = r['paired95_pp']
                bounds = f'[{ci[0]:+.1f},{ci[1]:+.1f}]' if ci else 'inconclusive'
                print(p['end'], round(p['training_s'], 1), elapsed, r['seat'], r['group'], r['initial'],
                      r['wins'], r['games'], f"{r['pp']:+.1f}", bounds)


if __name__ == '__main__':
    main()
