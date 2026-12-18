"""Read the two E118 Scratch value-context trials from local terminal snapshots.

From game/ run
python -B bench/neural/context_replicates.py .neural/cloud-context-e118/attempt-...
    --controller .neural/cloud-board-e116/after7.log [--json]

The trust boundary is the operator's frozen plan and attempt-specific receipts.
Locally we stream hashes, verify schedules and timing, and recompute outcomes.
Only the pinned worker checks model internals. No archive member is extracted
to disk, executed or loaded as a checkpoint. Intervals cluster by development
deal within a training seed. Rates per hour are observed gains since the shared
parent over this fixed budget, excluding panel runs, transfers and downtime.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path, PurePosixPath
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controller_log import launches
from critic_replicates import Member, spread
from critic_throughput import _block
from curve import difference
from dual_report import digest, require
from fork_curve import panel, read, rollouts
from scale import assignments, schedule, stats
from scorecard import SIDES, TRANSFER, evaluate, paired
import snapshot_delta as archive


PLAN = 'e239b75dab157c84f02d3e91dcd38271a68cb9f6f94074d57ba9f9fa15ad40f5'
LAUNCH = '740dc26d726e2fa2b7ada7c180db1b19b9b3bd9f030bdf656b27b5744852ef50'
REFERENCE = 'f64fb4c16b39aae9c409ccf4805b18339c4ea561896b4801108809173b8de575'
# Frozen scale settings including source, parent and dispatch hashes. Excludes
# the worker-specific Bun path, seed, deal namespace and the treatment flag.
COMMON = '6b34ae315857b903d2b623d4d682a0c5acda39a61805725ee5bed3ef495e1c23'
SEEDS = {'context-a': 97, 'context-b': 101}
ARMS = ('control', 'separate')
START, END, BLOCK = 245760, 249856, 2048
WORKER = ('The frozen paired job checks model configuration, full v2 schema, teacher-free metadata, '
          'game count, critic share and optimizer presence. Local checks cover checkpoint hashes, '
          'training logs, schedules, controls and paired results. No model tensors are loaded locally.')


def plan(root, *, pin=None):
    inputs = [read(root / (k + '.json')) for k in ('jobs', 'lanes', 'files')]
    jobs, _, files = inputs
    require(digest(json.dumps(inputs, sort_keys=True, separators=(',', ':')).encode()) == (PLAN if pin is None else pin),
            'Changed job plan, assignments or inputs')
    with (root / 'inputs.tar.gz').open('rb') as source:
        require(hashlib.file_digest(source, 'sha256').hexdigest() == jobs['inputs'], 'Changed frozen package')
    return files


def receipts(controller, attempt):
    """Return only terminal receipts under this queue signature and attempt."""
    slots = {f'{seed}-scratch-{arm}': i for i, seed in enumerate(SEEDS) for arm in (*ARMS, 'paired')}
    return terminal_receipts(controller, attempt, 'cloud-context-e118', LAUNCH, slots)


def terminal_receipts(controller, attempt, queue, launch, slots, *, training_marks=(0, (END - START) // BLOCK)):
    """Check the frozen device map and scope each completion to its launch and attempt."""
    result = {}
    active = pinned = False
    for line in launches(controller):
        fields = line.split()
        if line.startswith('dual plan '):
            active = False
            pinned = fields == ['dual', 'plan', queue, launch]
        elif line.startswith('attempt '):
            active = re.split(r'[/\\]', line.strip())[-1] == attempt.name
            if active:
                require(pinned, 'Wrong launch signature')
        elif active and len(fields) >= 3:
            # Simultaneous launches can concatenate the two device lines.
            for device, job in re.findall(r'device (\d+) (\S+)', line):
                if job in slots:
                    require(device == str(slots[job]), 'Incorrect device assignment')
            name = fields[0]
            if name in slots and fields[1] == 'completed':
                marks = (0,) if name.endswith('-paired') or '-pair-' in name else training_marks
                require(len(fields) == 6 and name not in result and int(fields[2]) > 0
                        and int(fields[3]) in marks and re.fullmatch('[0-9a-f]{64}', fields[4]),
                        'Duplicate or invalid completion for ' + name)
                result[name] = fields[4]
    return result


def snapshot(attempt, name, sha, *, max_checkpoints=2, max_mib=160, metrics_mib=48, checkpoint_mib=48):
    """Bounded PAX/regular members, retaining only small JSON and log bytes."""
    prefix, log = '.neural/' + name, 'reports/' + name + '.log'
    source, data, checkpoints = {}, {}, {}
    path = attempt / (name + '.tar.gz')
    require(path.stat().st_size <= max_mib << 20, 'Oversized archive')
    remaining = metrics_mib << 20
    with archive._input(path, source=source) as stream:
        require(source['source_sha256'] == sha, 'Wrong terminal digest for ' + name)
        while True:
            block = archive._read(stream, 512)
            if not any(block):
                trailer = stream.read(10241)
                require(512 <= len(trailer) <= 10240 and not any(trailer) and stream.tell() % 10240 == 0,
                        'Invalid archive trailer')
                break
            m, _ = archive._header(stream, block)
            key = m.name
            require(len(data) + len(checkpoints) < 256 and key not in data and key not in checkpoints and
                    (key == log or (not name.endswith('-paired') and '-pair-' not in name and key.startswith(prefix + '/') and
                     re.fullmatch(r'\.neural/(?:[\w-][.\w-]*/)*[\w-][.\w-]*\.(pt|jsonl?|log)', key))),
                    'Unexpected or duplicate output')
            if key.endswith('.pt'):
                require(0 < m.size <= checkpoint_mib << 20 and len(checkpoints) < max_checkpoints, 'Unexpected checkpoint')
                h = hashlib.sha256()
                archive._copy(stream, m.size, h.update)
                checkpoints[key] = h.hexdigest()
            else:
                remaining -= m.size
                require(m.size <= 8 << 20 and remaining >= 0, 'Oversized metrics')
                data[key] = archive._read(stream, m.size)
            require(not any(archive._read(stream, -m.size % 512)), 'Nonzero data padding')
    return Member(data, PurePosixPath(prefix)), checkpoints, data[log].decode('utf8')


def protocol(experiment, pins, seed, arm):
    fixed = experiment['fixed']
    split = arm == 'separate'
    expected = list(schedule(END, BLOCK, lane='scratch', at=START, separate_value_context=split))[-2:]
    common = {k: v for k, v in fixed.items() if k not in ('training', 'training_seed', 'runtime', 'separate_value_context')}
    require(digest(json.dumps(common, sort_keys=True, separators=(',', ':')).encode()) == COMMON
            and experiment['steps'] == expected and fixed['training'] == seed and fixed['training_seed'] == SEEDS[seed]
            and fixed.get('separate_value_context', False) is split, 'Unexpected Context training plan')
    verify_inputs(fixed, pins)
    return common


def verify_inputs(fixed, pins):
    anchor = fixed['anchor']
    require(anchor['games'] == START and anchor['parent'] == pins['.neural/long-f/experiment.json']
            and fixed['imitation'] == pins['.neural/study/imit-v2.pt']
            and fixed['rival'] == pins['.neural/long-d/imitation-049152.pt']
            and fixed['runtime']['version'] == '1.4.4' and fixed['runtime']['sha256'] == pins['bun'],
            'Unexpected Scratch training inputs')
    for kind, n in [('models', START), ('past', START - BLOCK)]:
        prefix = f'.neural/long-f/scratch-{n}'
        require(anchor[kind]['scratch'] == pins[prefix + '.pt'] != fixed['rival']
                and anchor['dispatch'][kind]['scratch'] == pins[prefix + '.dispatch.jsonl'], 'Wrong training anchor')


def check_launch(launch, fixed, step, arm, log, *, source='context-source', extra=(), past_root='.neural/long-f'):
    """Check the exact trainer arguments, allowing the worker's temporary directory."""
    path = PurePosixPath(launch['log'])
    directory = f"{fixed['training']}-scratch-{arm}"
    require(re.fullmatch(rf"scratch-{step['end']}\.\d+\.log", log)
            and path.name == log and path.parent.name == directory and path.parent.parent.name == '.neural',
            'Mismatched training output')
    parent = PurePosixPath('.neural/long-f') if step['start'] == START else path.parent
    flags = (f"--games 1024 --iterations 2 --pool varied --curriculum 0.1 --deals {fixed['training']} "
             f"--start {step['start']} --seed {fixed['training_seed']} --matched --profile --beliefs --selective "
             f"--width 192 --depth 3 --workers 16 --parallel 1024 --batch 1024 --lr {step['lr']} "
             "--entropy 0.003 --gae 0.8 --value-lambda 0.95 --kl-penalty 0.2 --runtime bun --groups 1 "
             "--binary --headless --deterministic --bf16 --cuda-graphs --resident --registration-prefix "
             "--bucket --persistent --ordinary-beliefs").split()
    if arm == 'separate':
        flags.append('--separate-value-context')
    flags.extend(extra)
    flags.extend('--progress 0.0 --progress-start 245760 --fade 253952 --teacher-free --checkpoint'.split())
    flags.extend([str(parent / f"scratch-{step['start']}.pt"), '--opponent', 'league', '--past',
                  f"{past_root}/scratch-{step['past']}.pt"])
    script = path.parent.parent / source / 'bench/neural/train.py'
    require(launch['command'][1:] == ['-B', '-u', str(script), 'ppo', '--output', str(path.with_suffix('.pt')), *flags],
            'Wrong training command')


def training(root, checkpoints, log, experiment, arm, *, baseline='control', points=(START, END), **launch_options):
    fixed, steps = experiment['fixed'], experiment['steps']
    commands = [json.loads(s) for s in log.splitlines() if s.startswith('{')]
    launches = [r for r in commands if 'command' in r]
    expected = ['panel.py'] * int(arm == baseline)
    indices = []
    for step in steps:
        indices.append(len(expected))
        expected.append('train.py')
        if step['end'] in points[1:]:
            expected.append('panel.py')
    require([PurePosixPath(r['command'][3]).name for r in launches] == expected,
            'Missing or restarted training segment')
    blocks, scheduled = [], []
    past_weights = {START: fixed['anchor']['models']['scratch'], START-BLOCK: fixed['anchor']['past']['scratch']}
    for i, step in zip(indices, steps, strict=True):
        record = read(root / f"scratch-{step['end']}.json")
        options = launch_options
        if step['past'] > START:
            options = dict(launch_options, past_root=PurePosixPath(launches[i]['log']).parent)
        check_launch(launches[i], fixed, step, arm, record['log'], **options)
        lines = (root / record['log']).read_text('utf8').splitlines()
        metrics = stats(lines, gae=.8)
        expected = assignments(fixed, step)
        past = past_weights[step['past']]
        require(record == dict(metrics, **step, past_sha256=past, log=record['log'],
                               sha256=checkpoints[str(root.name / f"scratch-{step['end']}.pt")])
                and record['assignments'] == expected and record['incomplete'] == 0
                and record['scheduled'] == BLOCK and math.isfinite(record['max_kl']),
                'Changed schedule, metrics, frozen opponent or checkpoint bytes')
        past_weights[step['end']] = record['sha256']
        records = [json.loads(line) for line in lines if line.startswith('{')]
        block = _block(records, record, launches[i]['time'], launches[i+1]['time'], fixed['games'])
        if blocks:
            require(block['prior_choices'] == blocks[-1]['prior_choices'] + 2 * blocks[-1]['choices'],
                    'Learner choice counter changed')
        blocks.append(block)
        scheduled.extend(expected)
    trainer = sum(b['seconds'] for b in blocks)
    wall = blocks[-1]['end'] - blocks[0]['start']
    if len(points) > 2:
        require(all(a['time'] < b['time'] for a, b in zip(launches, launches[1:]))
                and len(checkpoints) == len(steps) and len(set(past_weights.values())) == len(steps)+2
                and not set(past_weights.values()).intersection((fixed['rival'], fixed['imitation'])),
                'Invalid trajectory clock or checkpoint chain')
        # An interleaved panel can take longer than a training block.
        wall = sum(b['end'] - b['start'] for b in blocks)
    require(math.isfinite(wall) and wall > 0, 'Invalid training envelope')
    games = points[-1] - START
    return dict(games=games, wall_s=wall, trainer_s=trainer, games_per_hour=games*3600/wall,
                trainer_games_per_hour=games*3600/trainer, choices=sum(b['choices'] for b in blocks),
                assignments=scheduled, rollout_hashes=rollouts(root, experiment, 'scratch', verify_context=True),
                blocks=blocks, checkpoints=checkpoints)


def arm_data(attempt, pins, hashes, seed, arm):
    name = f'{seed}-scratch-{arm}'
    root, checkpoints, log = snapshot(attempt, name, hashes[name])
    experiment = read(root / 'experiment.json')
    common = protocol(experiment, pins, seed, arm)
    timing = training(root, checkpoints, log, experiment, arm)
    return common, timing, verified_panels(root, experiment['fixed'], checkpoints, REFERENCE)


def verified_panels(root, fixed, checkpoints, reference, *, points=(START, END)):
    initial = fixed['anchor']['models']['scratch']
    panels = []
    for n in points:
        sha = initial if n == START else checkpoints[str(root.name / f'scratch-{n}.pt')]
        folder, rows, field, games = panel(root, fixed, 'scratch', n, sha)
        settings = field[0]
        require(settings['reference'] == reference and settings['runtime'] == 'bun'
                and settings['max_steps'] == 3000 and not settings.get('profiles')
                and read(folder / 'report.json') == evaluate(rows, games=144, details=True),
                'Development protocol or score report changed')
        panels.append((rows, field, games))
    require(all(p[1] == panels[0][1] for p in panels[1:]), 'Changed field or controls after training')
    return panels


def change(new, old, seat, rivals):
    d = difference(new, old, seat, rivals)
    return dict(pp=d['delta'] * 100, paired95_pp=[v * 100 for v in d['paired95']] if d['paired95'] else None)


def outcomes(initial, control, separate, timing, saved):
    worker, results = [], []
    for seat in SIDES:
        for group in ('transfer', *TRANSFER, 'hard'):
            rivals = TRANSFER if group == 'transfer' else (group,)
            a, b, c = [paired(games, seat, rivals) for games in (initial, control, separate)]
            require(a['family_pairs'] == len(initial) == 144
                    and all(len({d.families[j] for d in initial}) == 12 for j in (0, 1)),
                    'Incomplete 12-by-12 family grid')
            worker.append(dict(end=END, seat=seat, group=group, games=b['games'], initial=a['wins'],
                               baseline=b['wins'], fork=c['wins'], baseline_rate=b['rate'], fork_rate=c['rate'],
                               **difference(separate, control, seat, rivals)))
            gains = {}
            for arm, games in zip(ARMS, (control, separate), strict=True):
                gain = change(games, initial, seat, rivals)
                gains[arm] = dict(gain, pp_per_training_hour=gain['pp'] * 3600 / timing[arm]['wall_s'])
            results.append(dict(seat=seat, group=group, games=a['games'], initial=a['wins'], hard_control=a['hard_wins'],
                                control=b['wins'], separate=c['wins'], since_initial=gains,
                                **change(separate, control, seat, rivals)))
    evidence = dict(treatment='separate_value_context', before=False, after=True, rows=worker,
                    initial_rollout=timing['control']['rollout_hashes'][0])
    require(saved == dict(start=START, deals=144, lanes=dict(scratch=evidence)),
            'The archived paired comparison disagrees with the recorded games')
    return results


def trial(attempt, pins, hashes, seed):
    name = f'{seed}-scratch-paired'
    _, _, log = snapshot(attempt, name, hashes[name])
    (common, left, a), (other, right, b) = [arm_data(attempt, pins, hashes, seed, arm) for arm in ARMS]
    require(common == other and left['assignments'] == right['assignments']
            and left['rollout_hashes'][0] == right['rollout_hashes'][0]
            and a[0][0] == b[0][0], 'Unmatched training, initial rollout or initial panel')
    timing = dict(control=left, separate=right)
    groups = [a[0][2], a[1][2], b[1][2]]
    return common, dict(seed=seed, training_seed=SEEDS[seed], training=timing,
                        caps={k: sum(len(d.capped) for d in g) for k, g in zip(('initial', *ARMS), groups)},
                        rows=outcomes(*groups, timing, json.loads(log)))


def report(attempt, controller):
    pins = plan(attempt.parent)
    hashes = receipts(controller, attempt)
    expected = {f'{seed}-scratch-{arm}' for seed in SEEDS for arm in (*ARMS, 'paired')}
    require(hashes.keys() == expected, 'Missing terminal receipts: ' + ', '.join(sorted(expected - hashes.keys())))
    (common, a), (other, b) = [trial(attempt, pins, hashes, seed) for seed in SEEDS]
    x, y = [r['training']['control'] for r in (a, b)]
    require(common == other and x['rollout_hashes'][0] != y['rollout_hashes'][0]
            and set(x['assignments']).isdisjoint(y['assignments']), 'Unmatched protocol or reused seed')
    summaries = [dict(seat=i['seat'], group=i['group'], pp=spread([i['pp'], j['pp']]))
                 for i, j in zip(a['rows'], b['rows'], strict=True)]
    return dict(checks=WORKER, attempt=attempt.name, archives=hashes, parent=common['anchor']['models']['scratch'],
                rival=common['rival'], trials=[a, b], separate_minus_control=summaries)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path, required=True)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    data = report(args.attempt, args.controller)
    if args.json:
        print(json.dumps(data, allow_nan=False))
        return
    print(WORKER)
    print('Matched development per seed. Paired 95% intervals cover deals within a seed.')
    for trial_data in data['trials']:
        print(trial_data['seed'], 'training seed', trial_data['training_seed'], 'caps', trial_data['caps'])
        for arm, t in trial_data['training'].items():
            print(f"  {arm} {t['games_per_hour']:.0f} games/h including startup, "
                  f"{t['trainer_games_per_hour']:.0f} trainer games/h")
        print('seat group games initial control separate split-control pp [95%] control/split pp/h since initial')
        for r in trial_data['rows']:
            ci = r['paired95_pp']
            bounds = f'[{ci[0]:+.1f}, {ci[1]:+.1f}]' if ci else 'inconclusive'
            rates = ' / '.join(f"{r['since_initial'][arm]['pp_per_training_hour']:+.1f}" for arm in ARMS)
            print(r['seat'], r['group'], r['games'], r['initial'], r['control'], r['separate'],
                  f"{r['pp']:+.1f}", bounds, rates)


if __name__ == '__main__':
    main()
