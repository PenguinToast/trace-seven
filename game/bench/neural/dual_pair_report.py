"""Offline paired Scratch replication. Read the attempt and its trusted local controller log."""
import argparse
import hashlib
import io
import json
import math
from pathlib import Path
import re
import sys
import tarfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, receipts, require


ROUNDS, GAMES, SEED = 4, 432, 53
ORDERS = {'dense-first': ('dense', 'padding'), 'padding-first': ('padding', 'dense')}
NOTE = ('Cold is iteration 0 of each process. Warm pools iterations 1–3 by elapsed time. '
        'Process wall includes startup. Identical deals provide no additional gameplay evidence. '
        'Launch overlap is unknown. Do not add device rates.')


def storage_digest(data):
    """Compare every tensor backing store, including optimizer and RNG, without loading pickle.

    The worker checks typed state equality. The offline check covers raw bytes and slot
    order only. Mapping names, shapes and scalar metadata live in the unread pickle.
    """
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        names = set(z.namelist())
        require(len(names) == len(z.infolist()) and len(names) < 4096
                and all(x.compress_type == zipfile.ZIP_STORED for x in z.infolist())
                and sum(x.file_size for x in z.infolist()) <= len(data), 'Invalid checkpoint ZIP')
        index, = [k for k in names if k.endswith('/data.pkl')]
        root = index.removesuffix('data.pkl')
        stores = {k for k in names if k.startswith(root + 'data/')}
        ordered = [f'{root}data/{i}' for i in range(len(stores))]
        require(stores and set(ordered) == stores and z.read(root + 'byteorder') == b'little',
                'Invalid numbered tensor storage')
        h = hashlib.sha256()
        for key in ordered:
            # Fixed-length digests preserve boundaries between adjacent storages.
            h.update(hashlib.sha256(z.read(key)).digest())
        return h.hexdigest()


def read_files(path, sha, *, prefix='', inputs=None):
    """Verify a complete object first, then read just the required regular files."""
    files = {}
    with path.open('rb') as raw:
        require(hashlib.file_digest(raw, 'sha256').hexdigest() == sha, path.name + ' receipt digest mismatch')
        raw.seek(0)
        with tarfile.open(fileobj=raw, mode='r|gz') as tar:
            for entry in tar:
                if not entry.name.startswith(prefix):
                    continue
                key = entry.name[len(prefix):]
                if inputs:
                    if key not in inputs:
                        continue
                elif not re.fullmatch(r'comparison\.json|[01](?:\.log|/(?:args\.json|000[0-3]'
                                      r'(?:\.(?:choices|audit))?\.json|000[0-3]\.pt))', key):
                    require(not re.fullmatch(r'\d+(?:\.log|/(?:args\.json|\d+\.(?:pt|json)))', key),
                            'Unexpected benchmark arm or round ' + key)
                    continue
                limit = 128 if inputs or key.endswith('.pt') else 8
                require(entry.isreg() and not entry.issparse() and key not in files
                        and 0 < entry.size <= limit << 20, 'Invalid archive entry ' + key)
                with tar.extractfile(entry) as stream:
                    data = stream.read()
                if inputs:
                    require(digest(data) == inputs[key], 'Changed frozen input ' + key)
                    files[key] = data if key.endswith('.json') else None
                elif key.endswith('.pt'):
                    files[key] = digest(data), storage_digest(data)
                else:
                    files[key] = data
    if inputs:
        require(files.keys() == inputs.keys(), 'Incomplete frozen inputs')
    return files


def option(args, key):
    require(args.count(key) == 1, 'Missing or duplicate ' + key)
    return args[args.index(key) + 1]


def registrations(root, plan, args):
    paths = dict(workload=args[1], parent=option(args, '--checkpoint'), simulator=option(args, '--exe'))
    manifest = json.loads((root / 'files.json').read_bytes())
    pins = {k: manifest[v] for k, v in paths.items()}
    inputs = read_files(root / 'inputs.tar.gz', plan['inputs'],
                        inputs={p: manifest[p] for p in paths.values()})
    rounds = json.loads(inputs[args[1]])['rounds']
    require(len(rounds) == ROUNDS, 'Expected four rounds')
    for j, spec in enumerate(rounds):
        require(set(spec) == {'seed', 'parallel', 'pairs', 'games'} and spec['seed'] == f'padding-d/{j}/0'
                and spec['games'] == len(spec['pairs']) == GAMES
                and all(isinstance(p, list) and len(p) == 2 for p in spec['pairs']), 'Unexpected deal plan')
        spec.update(parallel=int(option(args, '--parallel')), forced_passes=True, live_ice=True,
                    subroutines=True, captions=True, run_history=True, mode='policy', warmup=0)
    return pins, rounds


def checked_round(files, key, spec, update, verified, epochs):
    # Preserve insertion order down to card keys, since it affects physical shuffles.
    require(json.dumps(json.loads(files[key + '.json'])) == json.dumps(spec), key + ' changed ordered inputs')
    raw = files[key + '.choices.json']
    choices = json.loads(raw)
    audit = json.loads(files[key + '.audit.json'])
    checked = audit.pop('checked')
    require(audit['streamed'] is True and verified == dict(audit, verified=GAMES)
            and len(choices) == len(checked) == GAMES and all(
                c['deal'] == d and c['winner'] in ('runner', 'corp') and re.fullmatch('[0-9a-f]{64}', c['digest'])
                and 0 <= c['passes'] < c['steps'] and isinstance(choices[d], list)
                and c['steps'] - c['passes'] == len(choices[d])
                and all(type(x) is int and x >= 0 for x in choices[d])
                for d, c in enumerate(checked)), key + ' incomplete audit or actions')
    for field in ('replayed', 'disputed'):
        ids = audit[field]
        require(len(set(ids)) == len(ids) and all(type(d) is int and 0 <= d < GAMES for d in ids),
                key + ' invalid recovery')
    require(set(audit['disputed']) <= set(audit['replayed']), key + ' missing replay')
    rows = sum(map(len, choices))
    require(update['teacher_free'] is True and update['games'] == GAMES
            and update['corp_wins'] == sum(c['winner'] == 'corp' for c in checked)
            and update['forced_passes'] == sum(c['passes'] for c in checked)
            and all(re.fullmatch('[0-9a-f]{64}', update[k]) for k in ('behavior_sha256', 'rollout_sha256'))
            and 0 < update['decisions'] <= rows
            and all(e['steps'] == rows and e['choices'] == update['decisions'] for e in epochs),
            key + ' invalid training evidence')
    stats = dict(steps=sum(c['steps'] for c in checked), replayed=len(audit['replayed']),
                 disputed=len(audit['disputed']), decisions=update['decisions'])
    parity = dict(actions=digest(raw), checked=checked, replayed=audit['replayed'], disputed=audit['disputed'],
                  rollout=update['rollout_sha256'], behavior=update['behavior_sha256'], epochs=epochs)
    return stats, parity


def rates(times, decisions, wall=None):
    seconds = sum(t['total_s'] for t in times) if wall is None else wall
    games = len(times) * GAMES
    return dict(seconds=seconds, games=games, voluntary=sum(decisions), games_h=3600 * games / seconds,
                voluntary_s=sum(decisions) / seconds, ppo_s=sum(sum(t['epochs_s']) for t in times),
                staging_s=sum(t['staging_s'] for t in times))


def same_time(a, b):
    # Python's float summation changed in 3.12. Only timing aggregates get tolerance.
    return math.isclose(a, b, rel_tol=1e-12)


def arm(files, i, mode, row, hashes, args, pins, rounds):
    folder = f'{args[2]}/{i}'
    config = json.loads(files[f'{i}/args.json'])
    padded = mode == 'padding'
    require(config.pop('output') == folder and config.pop('catalogue_padding', False) is padded
            and not config.get('queued_ppo') and row['catalogue_padding'] is padded and row['queued'] is False
            and config['checkpoint'] == option(args, '--checkpoint') and config['exe'] == option(args, '--exe')
            and config['initial_sha256'] == config['checkpoint_sha256'] == pins['parent']
            and config['workload'] == args[1] and config['workload_sha256'] == pins['workload']
            and config['device'] == 'cuda' and config['seed'] == SEED and config['start_iteration'] == 0
            and config['parallel'] == rounds[0]['parallel'] and config['epochs'] == 2
            and config['iterations'] == ROUNDS and config['profile'] == 'manual-compact-6-pass'
            and all(config[k] is True for k in ('resumable', 'transfer', 'stream_audit', 'persistent_audit',
                                                'repair_mismatches')), folder + ' unexpected settings')
    log = [json.loads(line) for line in files[f'{i}.log'].splitlines()]
    updates = [r for r in log if 'iteration' in r]
    verified = [r for r in log if 'verified' in r]
    epochs = [r['ppo'] for r in log if 'ppo' in r]
    times = [r for r in log if 'total_s' in r]
    require([r['iteration'] for r in updates] == list(range(ROUNDS)) and len(epochs) == 2 * ROUNDS
            and len(times) == len(verified) == len(hashes) == ROUNDS, folder + ' missing rounds')
    evidence, counts = [], []
    for j, spec in enumerate(rounds):
        key = f'{i}/{j:04d}'
        sha, storage = files[key + '.pt']
        require(sha == hashes[j], key + ' checkpoint digest mismatch')
        totals, proof = checked_round(files, key, spec, updates[j], verified[j], epochs[2*j:2*j+2])
        counts.append(totals)
        evidence.append(dict(proof, storage=storage))
        t = times[j]
        require(len(t['epochs_s']) == 2 and min(t['epochs_s']) > 0 and t['staging_s'] >= 0
                and t['staging_s'] + sum(t['epochs_s']) < t['total_s'] < math.inf, key + ' invalid timing')
    decisions = [s['decisions'] for s in counts]
    full = rates(times, decisions)
    require(all(row[k] == sum(s[k] for s in counts) for k in counts[0])
            and row['games'] == full['games'] and full['seconds'] <= row['wall_s'] < math.inf
            and same_time(row['iterations_s'], full['seconds']) and same_time(row['ppo_s'], full['ppo_s'])
            and same_time(row['staging_s'], full['staging_s']), folder + ' totals')
    result = dict(mode=mode, checkpoints=hashes, replayed=row['replayed'], disputed=row['disputed'],
                  process=rates(times, decisions, row['wall_s']), cold=rates(times[:1], decisions[:1]),
                  warm=rates(times[1:], decisions[1:]), iterations=full)
    return result, config, evidence


def report(attempt, controller):
    root = attempt.parent
    plan = json.loads((root / 'jobs.json').read_bytes())
    lanes = json.loads((root / 'lanes.json').read_bytes())
    jobs = []
    for lane in lanes:
        job, = [j for j in plan['jobs'] if j['name'] in lane and '--pair' in j['args']]
        jobs.append(job)
    names = [j['name'] for j in jobs]
    require(len(names) == len(set(names)) == 2 and all(re.fullmatch('padding-[a-z]-scratch', n) for n in names),
            'Expected two Scratch pair jobs')
    hashes, starts = receipts(controller, attempt, names)
    devices = []
    for slot, job in enumerate(jobs):
        name, args = job['name'], job['args']
        pair = option(args, '--pair')
        require(pair in ORDERS and args[0].endswith('/submission_bench.py')
                and job['outputs'] == [args[2]] and args[2] == '.neural/' + name
                and option(args, '--lane') == 'scratch' and option(args, '--seed') == str(SEED)
                and '--catalogue-padding' in args and '--transfer' in args, name + ' plan')
        normalized = args[:2] + args[3:]
        normalized[normalized.index('--pair') + 1] = 'both'
        if slot == 0:
            command = normalized
            pins, rounds = registrations(root, plan, args)
        else:
            require(command == normalized and devices[0]['pair'] != pair, 'Expected opposing matched commands')
        files = read_files(attempt / (name + '.tar.gz'), hashes[name], prefix=args[2] + '/')
        comparison = json.loads(files['comparison.json'])
        require(all(comparison[k] == v for k, v in pins.items()) and comparison['lane'] == 'scratch'
                and comparison['device'] == 'cuda' and comparison['games_per_run'] == ROUNDS * GAMES
                and comparison['seed'] == SEED and comparison['iterations'] == ROUNDS
                and comparison['pair'] == pair and len(comparison['runs']) == len(comparison['checkpoints']) == 2,
                name + ' comparison inputs')
        arms = []
        for i, mode in enumerate(ORDERS[pair]):
            result, config, evidence = arm(files, i, mode, comparison['runs'][i],
                                           comparison['checkpoints'][i], args, pins, rounds)
            if not slot and not i:
                settings, reference = config, evidence
            require(config == settings, name + ' changed training controls')
            for j, proof in enumerate(evidence):
                for key, value in proof.items():
                    require(reference[j][key] == value, f'{name} {mode} round {j} changed {key}')
            arms.append(result)
        dense, padded = sorted(arms, key=lambda x: x['mode'])
        ratios = {k: dense[k]['seconds'] / padded[k]['seconds'] for k in ('cold', 'warm', 'iterations', 'process')}
        ratios['ppo'] = dense['iterations']['ppo_s'] / padded['iterations']['ppo_s']
        expected = dict(wall_s=ratios['process'], iterations_s=ratios['iterations'], ppo_s=ratios['ppo'])
        require(all(same_time(comparison['baseline_over_padding'][k], v) for k, v in expected.items()),
                name + ' inconsistent ratios')
        devices.append(dict(slot=slot, job=name, started_here=name in starts, archive_sha256=hashes[name],
                            pair=pair, arms=arms, dense_over_padding=ratios))
    return dict(note=NOTE, pins=pins, seed=SEED, games=ROUNDS * GAMES, devices=devices,
                rounds=[dict(seed=r['seed'], actions=p['actions'], storage=p['storage'])
                        for r, p in zip(rounds, reference)])


def render(data):
    lines = [data['note'], 'Matched controller digests, ordered inputs, audit records, actions, PPO and tensor storage bytes.']
    for device in data['devices']:
        state = 'started here' if device['started_here'] else 'followed, restored or start unconfirmed'
        lines.append(f"Lane {device['slot']} {device['job']} ({state})")
        lines.append('  mode     window      wall s   games/h  voluntary/s   PPO s   stage s')
        for result in device['arms']:
            for period in ('cold', 'warm', 'process'):
                lines.append(f"  {result['mode']:8s} {period:8s} "
                             '{seconds:8.2f} {games_h:9,.0f} {voluntary_s:12,.1f} {ppo_s:7.2f} {staging_s:9.2f}'
                             .format(**result[period]))
        lines.append('Dense/padding time ratios   cold {cold:.3f}   warm {warm:.3f}   process {process:.3f}'
                     .format(**device['dense_over_padding']))
    return '\n'.join(lines)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', required=True, type=Path)
    parser.add_argument('--json', action='store_true')
    opts = parser.parse_args()
    try:
        result = report(opts.attempt, opts.controller)
    except (ValueError, KeyError, TypeError, IndexError, OSError, EOFError, tarfile.TarError, zipfile.BadZipFile) as exc:
        parser.error(f'Invalid or incomplete benchmark: {exc}')
    print(json.dumps(result, indent=2, allow_nan=False) if opts.json else render(result))
