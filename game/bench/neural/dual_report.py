"""Offline E115 Scratch ABBA readback. Pass the local attempt and --controller dual1.log."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import tarfile


ABBA = (False, True, True, False)
WARNING = ('Each device ran four sequential timing replicas on the same deals. '
           'They provide no additional independent gameplay evidence. Do not add their rates.')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def receipts(path, attempt, names):
    """Ignore stale receipts from other attempts in a concatenated controller log."""
    current = False
    hashes, starts, following = {}, set(), set()
    for line in path.read_text(encoding='utf-8-sig').splitlines():
        if line.startswith('attempt '):
            current = re.split(r'[/\\]', line[8:].strip())[-1] == attempt.name
        if not current:
            continue
        fields = line.split()
        # Both launch threads can finish their text before either writes
        # its newline. The second device label then follows a timestamp.
        for slot, job in re.findall(r'(?<![^0-9\s])device (\S+) (\S+)', line):
            if job in names:
                require(int(slot) == names.index(job), 'Device lane mismatch')
                starts.add(job)
        if len(fields) >= 2 and fields[0] == 'following' and fields[1] in names:
            following.add(fields[1])
        if len(fields) >= 2 and fields[0] in names and fields[1] == 'completed':
            require(len(fields) == 6 and fields[0] not in hashes and int(fields[2]) > 0
                    and fields[3] == '0' and re.fullmatch('[0-9a-f]{64}', fields[4]),
                    'Invalid or duplicate terminal receipt')
            hashes[fields[0]] = fields[4]
    require(set(hashes) == set(names), 'Missing terminal controller receipt for this attempt')
    return hashes, starts - following


def read_archive(path, sha, root):
    """Validate the whole compressed object first. No extraction or model loading."""
    files = {}
    with path.open('rb') as raw:
        require(hashlib.file_digest(raw, 'sha256').hexdigest() == sha, f'{path.name} receipt digest mismatch')
        raw.seek(0)
        with tarfile.open(fileobj=raw, mode='r|gz') as archive:
            for entry in archive:
                key = entry.name.removeprefix(root + '/')
                if entry.name == key or not re.fullmatch(
                        r'comparison\.json|[0-3](?:\.log|/(?:args\.json|0000(?:\.(?:choices|audit))?\.json|0000\.pt))', key):
                    continue
                require(entry.isreg() and not entry.issparse() and key not in files and 0 < entry.size
                        and (key.endswith('.pt') or entry.size <= 8 << 20), 'Invalid archive entry ' + key)
                with archive.extractfile(entry) as stream:
                    if key.endswith('.pt'):
                        files[key] = hashlib.file_digest(stream, 'sha256').hexdigest()
                    else:
                        files[key] = stream.read()
    return files


def replica(files, i, row, args, pins, schedule):
    """Collect parity evidence independently of per-process timing and audit latency."""
    folder = f'{args[2]}/{i}'
    config = json.loads(files[f'{i}/args.json'])
    require(config.pop('output') == folder and config['checkpoint_sha256'] == pins['parent']
            and config['workload_sha256'] == pins['workload'] and config['workload'] == args[1]
            and config['checkpoint'] == args[args.index('--checkpoint') + 1]
            and config['exe'] == args[args.index('--exe') + 1] and config['iterations'] == 1
            and config['seed'] == 17 and config['parallel'] == schedule['parallel']
            and config.pop('catalogue_padding', False) is ABBA[i] and not config.get('queued_ppo')
            and row['catalogue_padding'] is ABBA[i] and row['queued'] is False, folder + ' settings')
    saved = files[f'{i}/0000.json']
    deal = json.loads(saved)
    # Preserve registration key order, which affects the physical shuffle.
    require(all(json.dumps(deal[k]) == json.dumps(v) for k, v in schedule.items()), folder + ' deals')
    audit = json.loads(files[f'{i}/0000.audit.json'])
    checked = audit['checked']
    raw = files[f'{i}/0000.choices.json']
    choices = json.loads(raw)
    games, decisions = row['games'], row['decisions']
    require(games == schedule['games'] == len(checked) == len(choices) and audit['streamed']
            and all(x['deal'] == j and x['winner'] in ('runner', 'corp')
                    and isinstance(choices[j], list) and len(choices[j]) == x['steps'] - x['passes']
                    and all(type(a) is int and a >= 0 for a in choices[j]) for j, x in enumerate(checked))
            and row['steps'] == sum(x['steps'] for x in checked), folder + ' incomplete audit or actions')
    log = [json.loads(line) for line in files[f'{i}.log'].splitlines()]
    update, = [r for r in log if 'iteration' in r]
    timer, = [r for r in log if 'total_s' in r]
    epochs = [r['ppo'] for r in log if 'ppo' in r]
    require(update['teacher_free'] is True and update['iteration'] == 0 and update['games'] == games
            and update['decisions'] == decisions and 0 < decisions <= sum(map(len, choices))
            and len(epochs) == 2 and all(e['choices'] == decisions for e in epochs), folder + ' PPO evidence')
    iteration, process = row['iterations_s'], row['wall_s']
    require(0 < iteration == timer['total_s'] <= process < math.inf
            and 0 <= row['staging_s'] == timer['staging_s'] < iteration
            and 0 < row['ppo_s'] == sum(timer['epochs_s']) < iteration, folder + ' timings')
    metrics = dict(replica=i, mode='padding' if ABBA[i] else 'dense', games=games, voluntary=decisions,
                   iteration_s=iteration, process_s=process, ppo_s=row['ppo_s'], staging_s=row['staging_s'],
                   iteration_games_h=3600 * games / iteration, process_games_h=3600 * games / process,
                   iteration_voluntary_s=decisions / iteration, process_voluntary_s=decisions / process)
    evidence = dict(settings=config, deals=digest(saved), actions=digest(raw), checked=checked,
                    replayed=audit['replayed'], disputed=audit['disputed'],
                    rollout=update['rollout_sha256'], behavior=update['behavior_sha256'], epochs=epochs)
    return metrics, evidence


def report(attempt, controller):
    root = attempt.parent
    jobs = json.loads((root / 'jobs.json').read_bytes())['jobs']
    lanes = json.loads((root / 'lanes.json').read_bytes())
    names = [lane[0] for lane in lanes]
    require(len(set(names)) == len(names) == 2 and all(re.fullmatch('padding-[a-z]-scratch', n) for n in names),
            'Expected two Scratch padding benchmarks')
    hashes, starts = receipts(controller, attempt, names)
    manifest = json.loads((root / 'files.json').read_bytes())
    devices, refs = [], []
    for slot, name in enumerate(names):
        job, = [j for j in jobs if j['name'] == name]
        args = job['args']
        require(args[0].endswith('/submission_bench.py') and '--catalogue-padding' in args
                and args[args.index('--lane') + 1] == 'scratch' and job['outputs'] == [args[2]]
                and re.fullmatch(r'\.neural/[a-z0-9-]+/workload\.json', args[1]), name + ' plan')
        if slot == 0:
            command = args[:2] + args[3:]
            pins = dict(workload=manifest[args[1]], parent=manifest[args[args.index('--checkpoint') + 1]],
                        simulator=manifest[args[args.index('--exe') + 1]])
            data = (root / 'overlay' / args[1]).read_bytes()
            require(digest(data) == pins['workload'], 'Changed local workload')
            schedule, = json.loads(data)['rounds']
            schedule['parallel'] = int(args[args.index('--parallel') + 1])
        require(command == args[:2] + args[3:], 'Different benchmark commands')
        files = read_archive(attempt / (name + '.tar.gz'), hashes[name], args[2])
        comparison = json.loads(files['comparison.json'])
        require(all(comparison[k] == v for k, v in pins.items()) and comparison['lane'] == 'scratch'
                and comparison['device'] == 'cuda' and comparison['games_per_run'] == schedule['games']
                and len(comparison['runs']) == 4, name + ' comparison inputs')
        rows = []
        for i, row in enumerate(comparison['runs']):
            metrics, evidence = replica(files, i, row, args, pins, schedule)
            rows.append(metrics)
            if i == 0:
                refs.append(evidence)
                if slot == 0:
                    first = json.loads(files['0/0000.choices.json'])
            require(evidence == refs[slot], f'{name} replica {i} changed ABBA evidence')
            if i >= 2:
                require(files[f'{i}/0000.pt'] == files[f'{3-i}/0000.pt'], name + ' unmatched checkpoint repeat')
        ratios = {key: (rows[0][key] + rows[3][key]) / (rows[1][key] + rows[2][key])
                  for key in ('process_s', 'iteration_s', 'ppo_s')}
        # Each mode has its own serialized metadata. Compare like for like
        # across devices, without loading checkpoints from a marketplace host.
        refs[slot]['checkpoint_bytes'] = [files[f'{i}/0000.pt'] for i in (0, 1)]
        devices.append(dict(slot=slot, job=name, started_here=name in starts, archive_sha256=hashes[name],
                            checkpoint_sha256=refs[slot]['checkpoint_bytes'],
                            choices_sha256=refs[slot]['actions'], replicas=rows, dense_over_padding=ratios))
    require(refs[0]['settings'] == refs[1]['settings'], 'Different training inputs')
    differences = [k for k in refs[0] if refs[0][k] != refs[1][k]]
    discrepancy = None
    if 'actions' in differences:
        second = json.loads(files['0/0000.choices.json'])
        for deal, (a, b) in enumerate(zip(first, second, strict=True)):
            if a != b:
                at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
                discrepancy = dict(deal=deal, choice=at, ordinals=[v[at] if at < len(v) else None for v in (a, b)])
                break
    telemetry = None
    load = attempt / 'load-summary.json'
    if load.exists():
        summary = json.loads(load.read_bytes())
        telemetry = {k: summary[k] for k in ('samples', 'errors', 'devices', 'overlap')}
        telemetry['scope'] = 'Whole attempt, both job flags active. Can include later jobs and setup.'
    return dict(note=WARNING, pins=pins, training_seed=refs[0]['settings']['seed'], deal_seed=schedule['seed'],
                games=schedule['games'], devices=devices, differences=differences,
                first_action_difference=discrepancy, telemetry=telemetry)


def render(data):
    lines = [data['note'], 'Verified both completed archive digests and matched input pins.',
             f"{data['games']} deals, seed {data['deal_seed']}, training seed {data['training_seed']}",
             'Cross-device differences: ' + (', '.join(data['differences']) or 'none in matched evidence')]
    if data['first_action_difference']:
        lines.append('First action difference (zero-based) ' + json.dumps(data['first_action_difference']))
    for device in data['devices']:
        lines.append(f"Lane {device['slot']} {device['job']} " +
                     ('started here' if device['started_here'] else 'followed, restored or start unconfirmed'))
        lines.append('  mode      iter s    proc s    PPO s   stage s  games/h iter    process  voluntary/s iter  process')
        for r in device['replicas']:
            lines.append('{replica} {mode:8s} {iteration_s:7.2f} {process_s:9.2f} {ppo_s:8.2f} {staging_s:9.2f}'
                         ' {iteration_games_h:13,.0f} {process_games_h:10,.0f} {iteration_voluntary_s:17,.1f}'
                         ' {process_voluntary_s:8,.1f}'.format(**r))
        lines.append('Dense/padding time ratio  iteration {iteration_s:.3f}  process {process_s:.3f}  PPO {ppo_s:.3f}'
                     .format(**device['dense_over_padding']))
    t = data['telemetry']
    if t and t['overlap']:
        overlap = t['overlap']
        lines.append(f"{t['scope']} {overlap['samples']}/{t['samples']} polls, "
                     f"{overlap['sampled_s']:.1f}s, {t['errors']} sampling errors")
        for i, key in enumerate(sorted(t['devices'])):
            util = overlap['gpu'][key]['util_pct']
            lines.append(f"Lane {i} {t['devices'][key]['name']} mean utilization "
                         + (f"{util['mean']:.1f}%" if util else 'unavailable'))
    else:
        lines.append('No paired telemetry available.')
    return '\n'.join(lines)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', required=True, type=Path)
    parser.add_argument('--json', action='store_true')
    opts = parser.parse_args()
    try:
        result = report(opts.attempt, opts.controller)
    except (ValueError, KeyError, TypeError, IndexError, OSError, EOFError, tarfile.TarError) as exc:
        parser.error(f'Invalid or incomplete benchmark: {exc}')
    print(json.dumps(result, indent=2, allow_nan=False) if opts.json else render(result))
    if result['differences']:
        raise SystemExit(1)
