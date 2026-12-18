"""Read completed Critic B/C Scratch jobs from a single dual-GPU attempt.

From game/, run
  python -B bench/neural/critic_throughput.py .neural/cloud-scratch-e115/attempt-929caa8fff014112ad6dc95f305ed130 --log dual4.log

Use scale's remote clock for every interval. Each training envelope runs
from a train.py command to the next scale subprocess launch, including
interpreter startup, shutdown and scale bookkeeping. Trainer seconds include
its own initialization. The final panel ends at the report log's archived
mtime. Neither controller upload times nor GPU utilization measure training
overlap. Count each fresh voluntary learner decision once across two passes.
"""
import argparse
from hashlib import sha256
import io
import json
import math
from pathlib import Path, PurePosixPath
import re
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import critic_replicates as critic
from gpu_load import METRICS, _aggregate


# The archived train.py does not emit its default --max-steps or --target-kl.
# Only infer them for the exact reviewed source in files.json.
_TRAIN = '73a00cdd1cec9bed1f3200d46124484473f82377e7bc80975637c869bec58e4f'


def _seconds(x):
    if type(x) not in (int, float) or not math.isfinite(x) or x <= 0:
        raise ValueError('Expected positive finite seconds')
    return x


def _count(n):
    if type(n) is not int or n < 0:
        raise ValueError('Expected a nonnegative count')
    return n


def _option(args, flag):
    if args.count(flag) != 1:
        raise ValueError(f'Expected exactly one {flag}')
    return args[args.index(flag) + 1]


def _block(records, row, start, end, games):
    """Require two identical populations per update, never divide an arbitrary sum by two."""
    markers = [r for r in records if any(k in r for k in ('ordinary_finishes', 'ppo', 'iteration_seconds'))]
    if len(markers) != 4 * len(row['assignments']) or any('early_stop' in r for r in records):
        raise ValueError('Expected two complete PPO passes per rollout')
    steps = choices = completed = 0
    rollout = ppo = save = 0.
    for i, schedule in enumerate(row['assignments']):
        deal, a, b, clock = markers[i * 4:i * 4 + 4]
        if ('ordinary_finishes' not in deal or 'ppo' not in a or 'ppo' not in b or 'iteration_seconds' not in clock
                or deal['schedule'] != schedule or deal['iteration'] != i + 1 or deal['scheduled'] != games
                or _count(deal['completed']) > games):
            raise ValueError('Invalid rollout sequence')
        n, k = _count(a['ppo']['steps']), _count(a['ppo']['choices'])
        if (not 0 < k <= n or (n, k) != (b['ppo']['steps'], b['ppo']['choices'])
                or n != sum(deal['learner'].values())):
            raise ValueError('Mismatched learner steps or decisions between PPO passes')
        steps += n
        choices += k
        completed += deal['completed']
        rollout += _seconds(deal['rollout_seconds'])
        ppo += _seconds(clock['ppo_seconds'])
        save += _seconds(clock['save_seconds'])
    seconds = _seconds(row['seconds'])
    if (row['scheduled'] != games * len(row['assignments']) or completed != row['scheduled'] - row['incomplete']
            or steps != sum(row['learner_steps'].values()) or not 0 <= row['exercises'] <= row['scheduled']
            or rollout + ppo + save > seconds + .05 or seconds > end - start + .01):
        raise ValueError('Inconsistent trainer totals or launch envelope')
    return dict(start=start, end=end, seconds=seconds, completed=completed, incomplete=row['incomplete'],
                exercises=row['exercises'], learner_steps=steps, choices=choices, rollout_s=rollout,
                ppo_s=ppo, save_s=save, peak_MiB=_seconds(row['peak_MiB']), max_kl=row['max_kl'],
                prior_choices=_count(records[0]['prior_choices']))


def _report_end(path, name, digest):
    """queue_pack writes the final scale log first. Bind that header to the verified bytes."""
    if path.is_symlink() or not path.is_file() or path.stat().st_size > 192 * 1024**2:
        raise ValueError('Unsafe timing archive')
    raw = path.read_bytes()
    if sha256(raw).hexdigest() != digest:
        raise ValueError('Archive changed while reading final timestamp')
    with tarfile.open(fileobj=io.BytesIO(raw), mode='r|gz') as tar:
        report = tar.next()
        if report is None or report.name != f'reports/{name}.log':
            raise ValueError('Expected final job log first')
        return _seconds(report.mtime)


def _timeline(root, name, plan, finish, share):
    report = root.data[f'reports/{name}.log'].decode('utf8')
    lines = [json.loads(line) for line in report.splitlines() if line.startswith('{')]
    runs = [r for r in lines if 'command' in r]
    summaries = [r for r in lines if 'scheduled' in r]
    steps, fixed = plan['steps'], plan['fixed']
    first = fixed['anchor']['games']
    # The quarter fork reuses the initial panel. No synthetic evaluation time.
    initial = int(share == 1.)
    expected = ['panel.py'] * initial + ['train.py'] * len(steps) + ['panel.py']
    if ([PurePosixPath(r['command'][3]).name for r in runs] != expected or len(summaries) != len(steps)
            or len(lines) != len(steps) + len(runs) + 2):
        raise ValueError('Missing, restarted or unexpected subprocess sequence')
    times = [_seconds(r['time']) for r in runs] + [_seconds(finish)]
    if any(x >= y for x, y in zip(times, times[1:])):
        raise ValueError('Nonmonotone remote timestamps')
    panels = []
    for i, checkpoint in ([(0, first)] if initial else []) + [(len(runs) - 1, steps[-1]['end'])]:
        summary = critic.read(root / f'scratch-{checkpoint:06d}-dev.json')
        if (PurePosixPath(runs[i]['log']).name != summary['report'] + '.log'
                or summary['end'] != checkpoint or 'initial_from' in summary):
            raise ValueError('Incorrect panel boundary')
        panels.append((times[i], times[i + 1]))
    blocks = []
    for i, step in enumerate(steps):
        run = runs[i + initial]
        cmd = run['command']
        file = root / f"scratch-{step['end']:06d}.pt"
        row = critic.read(file.with_suffix('.json'))
        if (row != summaries[i] or any(row.get(k) != v for k, v in step.items())
                or not 0 <= row['incomplete'] <= .005 * row['scheduled'] or not math.isfinite(row['max_kl'])
                or any(flag in cmd for flag in ('--max-steps', '--epochs', '--target-kl'))
                or sha256(file.read_bytes()).hexdigest() != row['sha256']
                or not re.fullmatch(rf"scratch-{step['end']:06d}\.\d+\.log", row['log'])
                or PurePosixPath(run['log']).name != row['log']
                or PurePosixPath(_option(cmd, '--output')).with_suffix('.log').name != row['log']
                or cmd[4] != 'ppo' or '--teacher-free' not in cmd or '--matched' not in cmd
                or _option(cmd, '--start') != str(step['start'])
                or _option(cmd, '--seed') != str(fixed['training_seed'])
                or _option(cmd, '--deals') != fixed['training']
                or _option(cmd, '--games') != str(fixed['games'])
                or _option(cmd, '--iterations') != str(len(row['assignments']))):
            raise ValueError('Training launch, checkpoint or summary mismatch')
        records = [json.loads(s) for s in (root / row['log']).read_text('utf8').splitlines() if s.startswith('{')]
        block = _block(records, row, times[i + initial], times[i + initial + 1], fixed['games'])
        if blocks and block['prior_choices'] != blocks[-1]['prior_choices'] + 2 * blocks[-1]['choices']:
            raise ValueError('Discontinuous optimizer choice counter')
        blocks.append(block)
    return blocks, panels


def _job(folder, job, completed, files, slot, seed, arm):
    name, cmd = job['name'], job['args']
    share = 1. if arm == 'control' else .25
    if (not re.fullmatch(r'\.neural/critic-[abc]-source/bench/neural/scale.py', cmd[0])
            or cmd[1] != '.neural/' + name or _option(cmd, '--lane') != 'scratch'
            or _option(cmd, '--deals') != seed or _option(cmd, '--training-seed') != str(critic.SEEDS[seed])
            or (float(_option(cmd, '--critic-share')) if '--critic-share' in cmd else 1.) != share):
        raise ValueError('Unexpected scale job')
    root, digest = critic.archive(folder, job, completed)
    plan = critic.read(root / 'experiment.json')
    settings = critic.protocol(plan['fixed'], seed, 'scratch', files)
    trainer = files[str(PurePosixPath(cmd[0]).with_name('train.py'))]
    limits = dict(max_steps=3000, target_kl=.02) if trainer == _TRAIN else None
    settings.pop('critic_share', None)
    summary, _ = critic.training(root, plan, 'scratch', share)
    finish = _report_end(folder / (name + '.tar.gz'), name, digest)
    blocks, panels = _timeline(root, name, plan, finish, share)
    totals = {k: sum(b[k] for b in blocks) for k in
              ('completed', 'incomplete', 'exercises', 'choices', 'learner_steps', 'rollout_s', 'ppo_s', 'save_s')}
    seconds = summary['seconds']
    envelope = blocks[-1]['end'] - blocks[0]['start']
    if totals['completed'] + totals['incomplete'] != summary['games']:
        raise ValueError('Incorrect total game count')
    job_info = dict(name=name, slot=slot, sha256=digest, blocks=blocks, panels=panels, limits=limits,
                    scheduled=summary['games'], trainer_s=seconds, train_s=envelope,
                    outside_trainer_s=envelope - seconds, panel_s=sum(b - a for a, b in panels),
                    peak_MiB=max(b['peak_MiB'] for b in blocks), max_kl=max(b['max_kl'] for b in blocks),
                    trainer_games_h=totals['completed'] * 3600 / seconds,
                    train_games_h=totals['completed'] * 3600 / envelope,
                    choices_s=totals['choices'] / envelope, **totals)
    return job_info, (settings, plan['fixed']['source'], trainer, files[cmd[0]])


def _intersection(x, y):
    return max(0., min(x[1], y[1]) - max(x[0], y[0]))


def overlap(jobs):
    """Do not prorate game counts into partially overlapping blocks."""
    lanes = [[job for job in jobs if job['slot'] == slot] for slot in (0, 1)]
    if not all(lanes):
        return None
    timelines = [[], []]
    for lane, rows in enumerate(lanes):
        for job in rows:
            timelines[lane].extend(job['panels'])
            timelines[lane].extend((b['start'], b['end']) for b in job['blocks'])
        spans = sorted(timelines[lane])
        if any(end > start for (_, end), (start, _) in zip(spans, spans[1:])):
            raise ValueError('Overlapping commands on a single GPU')
    pairs = []
    for a in lanes[0]:
        for b in lanes[1]:
            x = a['blocks'][0]['start'], a['blocks'][-1]['end']
            y = b['blocks'][0]['start'], b['blocks'][-1]['end']
            both = _intersection(x, y)
            panel = (sum(_intersection(x, p) for p in b['panels'])
                     + sum(_intersection(y, p) for p in a['panels']))
            if both or panel:
                pairs.append(dict(jobs=[a['name'], b['name']], both_train_s=both, train_panel_s=panel))
    interior = []
    for slot in (0, 1):
        blocks = [b for j in lanes[slot] for b in j['blocks'] if any(
            other['blocks'][0]['start'] <= b['start'] and b['end'] <= other['blocks'][-1]['end']
            for other in lanes[1 - slot])]
        if blocks:
            seconds = sum(b['end'] - b['start'] for b in blocks)
            games = sum(b['completed'] for b in blocks)
            choices = sum(b['choices'] for b in blocks)
            interior.append(dict(slot=slot, blocks=len(blocks), seconds=seconds, completed=games,
                                 games_h=games * 3600 / seconds, choices_s=choices / seconds))
    both = sum(p['both_train_s'] for p in pairs)
    train_panel = sum(p['train_panel_s'] for p in pairs)
    union = sum(j['train_s'] for j in jobs) - both
    wall = max(y for lane in timelines for _, y in lane) - min(x for lane in timelines for x, _ in lane)
    games = sum(j['completed'] for j in jobs)
    # At most the non-trainer parts of each envelope can be absent from
    # the intersection, allowing for per-process seconds rounded to 0.01 s.
    slack = sum(max(0., j['outside_trainer_s']) + .005 * len(j['blocks']) for j in jobs)
    return dict(both_train_s=both, both_main_s_lower_bound=max(0., both - slack),
                train_panel_s=train_panel, train_union_s=union, wall_s=wall,
                completed=games, union_games_h=games * 3600 / union, wall_games_h=games * 3600 / wall,
                pairs=pairs, interior=interior)


def joint_load(path, jobs):
    """Intersect worker time with both training envelopes. Leave gaps in place."""
    return _timed_load(path, jobs, None)


def slot_load(path, jobs, slot):
    """Use the entire half-open trainer windows on one GPU, regardless of the other."""
    if slot not in (0, 1):
        raise ValueError('Expected a dual GPU slot')
    return _timed_load(path, [j for j in jobs if j['slot'] == slot], slot)


def _timed_load(path, jobs, slot):
    with path.open(encoding='utf8') as f:
        header = json.loads(next(f))
        rows = [json.loads(line) for line in f if line.endswith('\n')]
    ids = header['devices']
    interval = _seconds(header['interval'])
    start = _seconds(header['start_unix'])
    identities = [row['identity'] for row in rows if 'identity' in row]
    if (not header['gated'] or len(set(ids)) != 2 or ids != sorted(ids)
            or len(identities) != 1 or set(identities[0]) != set(ids)
            or any(identities[0][uid]['uuid'] != uid for uid in ids)):
        raise ValueError('Expected the dual controller GPU order and one stable assignment')
    samples = []
    previous = -1.
    window = None
    for row in rows:
        if 'gpu' not in row and 'error' not in row:
            continue
        t = row['t']
        if not math.isfinite(t) or t < 0 or t <= previous:
            raise ValueError('Nonmonotone device samples')
        previous = t
        # The sampler records elapsed time since just before writing start_unix.
        # Keep boundary polls out of the simultaneous measurements only.
        when = start + t
        margin = interval if slot is None else 0
        inside = [j for j in jobs if j['blocks'][0]['start'] + margin <= when
                  < j['blocks'][-1]['end'] - margin]
        expected = {0, 1} if slot is None else {slot}
        if len(inside) != len(expected) or {j['slot'] for j in inside} != expected or 'error' in row:
            samples.append({})
            continue
        pair = tuple(j['name'] for j in inside)
        if window != pair:
            samples.append({})
            window = pair
        if (set(row['gpu']) != set(ids) or len(row['busy']) != 2
                or any(type(active) is not bool for active in row['busy'])
                or any(set(r) != set(METRICS) or type(r['util_pct']) not in (int, float)
                       or not 0 <= r['util_pct'] <= 100 for r in row['gpu'].values())):
            raise ValueError('Invalid simultaneous GPU readings')
        samples.append(row if slot is None or row['busy'][slot] else {})
    if slot is not None:
        device = ids[slot]
        stats = _aggregate(samples, [device], interval, False)
        return dict(slot=slot, samples=stats['samples'], sampled_s=stats['sampled_s'], gpu=stats['gpu'][device])
    summary = _aggregate(samples, ids, interval, True)
    # A slot is assigned by sorted device UUID, independently of nvidia-smi index.
    summary['gpu'] = [summary['gpu'][uid] for uid in ids]
    return summary


def study(folder, log='dual4.log', *, load=False):
    root = folder.parent
    if not re.fullmatch(r'[\w.-]+\.log', log) or (root / log).is_symlink():
        raise ValueError('Expected a local controller log')
    lines = (root / log).read_text(encoding='utf8', errors='replace').splitlines()
    attempts = [s.replace('\\', '/').split('/')[-1] for s in lines if s.startswith('attempt ')]
    if attempts != [folder.name]:
        raise ValueError('Controller log does not identify this attempt')
    completed = critic.receipts(root)
    files = critic.read(root / 'files.json')
    plan = critic.read(root / 'jobs.json')['jobs']
    names = {j['name']: j for j in plan}
    lanes = critic.read(root / 'lanes.json')
    if len(names) != len(plan) or len(lanes) != 2:
        raise ValueError('Expected unique jobs and a dual plan')
    jobs, pending, seeds, common = [], [], set(), None
    for seed in ('critic-b', 'critic-c'):
        for arm in critic.ARMS:
            name = f'{seed}-scratch-{arm}'
            job = names[name]
            slots = [i for i, lane in enumerate(lanes) for k in lane if k == name]
            if len(slots) != 1:
                raise ValueError('Ambiguous lane assignment')
            seeds.add((seed, slots[0]))
            # The same folder can also contain valid but unfinished generations.
            if not any(line.startswith(name + ' completed ') for line in lines):
                pending.append(name)
                continue
            devices = [line.split()[1] for line in lines if re.fullmatch(rf'device [01] {name} [0-9.]+', line)]
            if (devices != [str(slots[0])] or len(completed.get(name, set())) != 1
                    or not any(re.fullmatch(rf'{name} completed \d+ 4 {next(iter(completed[name]))} [0-9.]+', line)
                               for line in lines)):
                raise ValueError(f'Expected a unique completed receipt and device assignment for {name}')
            row, protocol = _job(folder, job, completed, files, slots[0], seed, arm)
            if common is not None and common != protocol:
                raise ValueError('Mismatched schedules, parent or source')
            common = protocol
            jobs.append(row)
    if len(seeds) != 2 or len({slot for _, slot in seeds}) != 2:
        raise ValueError('Expected each seed on a distinct GPU')
    result = dict(jobs=jobs, pending=pending, overlap=overlap(jobs))
    if load and result['overlap']:
        result['joint_load'] = joint_load(folder / 'load.jsonl', jobs)
    return result


def display(report):
    for j in report['jobs']:
        print(f"GPU {j['slot']} {j['name']}  {j['completed']:,}/{j['scheduled']:,} completed "
              f"({j['exercises']} exercises, {j['incomplete']} incomplete)  {j['choices']:,} decisions")
        print(f"  Trainer {j['trainer_s']:.2f}s {j['trainer_games_h']:,.0f} games/h   "
              f"Envelope {j['train_s']:.2f}s {j['train_games_h']:,.0f} games/h {j['choices_s']:,.0f} decisions/s")
        extra = j['trainer_s'] - j['rollout_s'] - j['ppo_s'] - j['save_s']
        print(f"  Rollout {j['rollout_s']:.2f}s  PPO {j['ppo_s']:.2f}s  Save {j['save_s']:.2f}s  "
              f"Other trainer {extra:.2f}s  Outside trainer {j['outside_trainer_s']:.2f}s  "
              f"Panels {j['panel_s']:.2f}s  Peak {j['peak_MiB']} MiB")
    if report['jobs'] and report['jobs'][0]['limits']:
        limits = report['jobs'][0]['limits']
        print(f"Training defaults: {limits['max_steps']} steps/game, KL stop {limits['target_kl']}. "
              "The training logs count unfinished games without assigning a cap cause.")
    if stats := report.get('joint_load'):
        print(f"Both training, {stats['samples']} polls spanning {stats['sampled_s']:.2f}s")
        if stats['samples']:
            for slot, data in enumerate(stats['gpu']):
                print(f"  Slot {slot} mean GPU busy {data['util_pct']['mean']:.2f}%")
            print(f"  Both at least 80% busy in {stats['both_ge80_fraction']:.2%} of polls")
            if stats['container']['mean_cpu_cores'] is not None:
                print(f"  Mean container CPU cores {stats['container']['mean_cpu_cores']:.2f}")
    if report['pending']:
        print('No completion receipt, excluded:', ', '.join(report['pending']))
    if o := report['overlap']:
        print(f"Verified jobs only. Both training envelopes {o['both_train_s']:.2f}s "
              f"(trainer main overlap >={o['both_main_s_lower_bound']:.2f}s), train/panel {o['train_panel_s']:.2f}s")
        print(f"  Across GPUs {o['union_games_h']:,.0f} games/h in {o['train_union_s']:.2f}s training union, "
              f"{o['wall_games_h']:,.0f} games/h in {o['wall_s']:.2f}s including panels and intervening gaps.")
        for row in o['interior']:
            print(f"  GPU {row['slot']} {row['blocks']} whole blocks inside the other training envelope: "
                  f"{row['games_h']:,.0f} games/h, {row['choices_s']:,.0f} decisions/s")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--log', default='dual4.log')
    parser.add_argument('--json', action='store_true')
    parser.add_argument('--load', action='store_true', help='Align worker load.jsonl to joint training')
    args = parser.parse_args()
    try:
        result = study(args.attempt, args.log, load=args.load)
        if args.json:
            print(json.dumps(result, allow_nan=False))
        else:
            display(result)
    except (ValueError, OSError, RuntimeError, TypeError, KeyError, IndexError, tarfile.TarError) as exc:
        parser.error(str(exc))
