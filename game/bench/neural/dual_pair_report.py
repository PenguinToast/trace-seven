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
        'Process wall includes startup. Identical deals provide no additional gameplay evidence. ')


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


def read_files(path, sha, *, prefix='', inputs=None, stamps=None):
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
                                      r'(?:\.(?:choices|audit|provisional|disputed))?\.json|000[0-3]\.pt))', key):
                    require(not re.fullmatch(r'\d+(?:\.log|/(?:args\.json|\d+\.(?:pt|json)))', key),
                            'Unexpected benchmark arm or round ' + key)
                    continue
                limit = 128 if inputs or key.endswith('.pt') else 8
                require(entry.isreg() and not entry.issparse() and key not in files
                        and 0 < entry.size <= limit << 20, 'Invalid archive entry ' + key)
                with tar.extractfile(entry) as stream:
                    data = stream.read()
                if stamps is not None:
                    stamps[key] = entry.mtime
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
    stats, proof, rows = checked_rollout(files, key, spec, update, verified)
    require(all(e['steps'] == rows and e['choices'] == update['decisions'] and 'block_sample' not in e
                for e in epochs), key + ' invalid training evidence')
    return stats, dict(proof, epochs=epochs)


def checked_rollout(files, key, spec, update, verified):
    '''Bind a complete rollout to the independent referee before checking learner coverage.'''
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
            and 0 < update['decisions'] <= rows,
            key + ' invalid training evidence')
    stats = dict(steps=sum(c['steps'] for c in checked), replayed=len(audit['replayed']),
                 disputed=len(audit['disputed']), decisions=update['decisions'])
    parity = dict(actions=digest(raw), checked=checked, replayed=audit['replayed'], disputed=audit['disputed'],
                  rollout=update['rollout_sha256'], behavior=update['behavior_sha256'])
    return stats, parity, rows


def rates(times, decisions, wall=None):
    seconds = sum(t['total_s'] for t in times) if wall is None else wall
    games = len(times) * GAMES
    return dict(seconds=seconds, games=games, voluntary=sum(decisions), games_h=3600 * games / seconds,
                voluntary_s=sum(decisions) / seconds, ppo_s=sum(sum(t['epochs_s']) for t in times),
                staging_s=sum(t['staging_s'] for t in times))


def same_time(a, b):
    # Python's float summation changed in 3.12. Only timing aggregates get tolerance.
    return math.isclose(a, b, rel_tol=1e-12)


CREDIT_PLAN = '51834298dcdceb56e00aa50b9b54e31a3bfe184d2c3ccf4bd35786243e746821'
CREDIT_LAUNCH = '2737c6711074f0782d35f536bac36e76e4fa6c54b231147f15a9561ef0f6d43e'
CREDIT_ORDERS = {'serial-first': ('serial', 'overlap'), 'overlap-first': ('overlap', 'serial')}
PADDING_PLAN = 'bcbdced37e183023a127635cfa23095034e65a6a05c9e5bdbb957172e129a62d'
PADDING_LAUNCH = 'dca35a9a60a8524b0050de2473a47f1ec5ed5d3b40502ca60b30906d888169d3'


ACTOR_PLAN = 'b218046863abd3454c7c7afbcbba681e7d9ad7505f6e61b5e61cb50de071e760'
ACTOR_LAUNCH = '3d30539c59b17702df8167a66b48202774f9b60095f4e3ca9a1994e7529a1864'
ACTOR_ORDERS = {'stock-first': ('stock', 'actor'), 'actor-first': ('actor', 'stock')}
SEGMENT_PLAN = 'aa3a4a2beea92ea03b5358842b3470b2b73e8ba62d1797315d5b30798ad41bee'
SEGMENT_LAUNCH = '6a0dd15e9e85f3dc19ecd3e3443c7acb0973cecf5e1f4d00a5cc82436a436b9e'
SEGMENT_ORDERS = {'padding-first': ('padding', 'segment'), 'segment-first': ('segment', 'padding')}


PREFILL_PLAN = 'd1c262377effb9f626991eccdd4246cfd0f7b6c0906dece16a92d6b9f37d96ae'
PREFILL_LAUNCH = '4bdcee98bd1e52c900e353879a528975735156e09fd9fa536cf776b8f2bcf736'
PREFILL_ORDERS = {'padding-first': ('padding', 'no-prefill'), 'no-prefill-first': ('no-prefill', 'padding')}


COMBINED_PLAN = '2abd310cd72c3c83041b7d03fa856f8303749d806e13713e63a7738c9e8d0fed'
COMBINED_LAUNCH = 'd3b51cd5407b6d54d88af08bb0093bd242d855f4a180c29c3cd32959fa4c2f60'
COMBINED_ORDERS = {'no-prefill-first': ('no-prefill', 'combined'), 'combined-first': ('combined', 'no-prefill')}
# E269 and E288 independently reproduced these four action streams and tensor stores.
LEARNER_REFERENCE = '1234a88e4b7dc9fdff657231d899ec6d801b6d551c8a2a616dd6058f6b754d7d'
LEARNER_LABELS = {'padding_over_segment': 'Padding/segment',
                  'padding_over_no_prefill': 'Padding/no-prefill',
                  'no_prefill_over_early': 'No-prefill/early',
                  'no_prefill_over_socket': 'Pipe/socket',
                  'no_prefill_over_referee': 'E248/E308 referee',
                  'no_prefill_over_menu': 'No-prefill/menu',
                  'no_prefill_over_combined': 'No-prefill/combined'}


def check_learner_reference(output):
    from index_replicates import fingerprint
    ref = [output[k] for k in ('pins', 'seed', 'games', 'rounds')]
    require(fingerprint(ref) == LEARNER_REFERENCE, 'Changed E269/E288 workload, action tape or checkpoint storage')


def check_referee(result, mode, manifest):
    from referee_bench import MODES
    script = '.neural/actor-a-source/bench/rust/' + MODES[mode]
    require(result['referee_sha256'] == manifest[script] and result['referee_calls'] == ROUNDS,
            'Expected the pinned TS referee once per streamed round')


def learner_bench(args):
    require(sum(args.count(flag) for flag in ('--early-order', '--socket-order', '--referee-order', '--menu-order',
                                             '--combined-order', '--prefill-order', '--segment-order')) <= 1,
            'Mixed learner treatments')
    if '--early-order' in args:
        import early_bench
        return early_bench
    if '--socket-order' in args:
        import socket_bench
        return socket_bench
    if '--referee-order' in args:
        import referee_bench
        return referee_bench
    if '--menu-order' in args:
        import menu_pointer
        return menu_pointer
    if '--combined-order' in args:
        import combined_bench
        return combined_bench
    if '--prefill-order' in args:
        import prefill_bench
        return prefill_bench
    if '--segment-order' in args:
        import segment_bench
        return segment_bench
    return None


def credit_times(mode, row, times, verified):
    """Credit is charged once. Early work is included even if an audit invalidated it."""
    overlap = mode == 'overlap'
    require(row['overlap_credit'] is overlap, 'Wrong credit comparison arm')
    for t, check in zip(times, verified, strict=True):
        require(('early_credit_s' in t) == ('reused_credit' in t) == overlap
                and 0 <= t.get('early_credit_s', 0) <= t['credit_s']
                and type(t.get('reused_credit', False)) is bool, 'Invalid early credit')
        if set(check['replayed']) - set(check['disputed']):
            require(t.get('early_credit_s', 0) == 0, 'Speculated after retirement')
        if t.get('reused_credit'):
            require(t['early_credit_s'] > 0 and not check['replayed'] and not check['disputed'],
                    'Reused credit after recovery or without preparation')
        parts = [t['rollout_s'], t['credit_s'], t['staging_s'], *t['epochs_s'], t['save_s']]
        audit = [check[k] for k in ('native_s', 'audit_s', 'recovery_s')]
        require(all(0 <= v < math.inf for v in parts + audit) and sum(audit) <= t['rollout_s']
                and same_time(sum(parts), t['total_s']), 'Invalid credit phase timing')
    phases = {k: sum(t.get(k, 0.) for t in times) for k in ('rollout_s', 'credit_s', 'early_credit_s', 'save_s')}
    phases.update({k: sum(c[k] for c in verified) for k in ('audit_s', 'native_s', 'recovery_s')})
    reused = sum(t.get('reused_credit', False) for t in times)
    require(all(same_time(row[k], v) for k, v in phases.items()) and row['reused_rounds'] == reused
            and row['peak_MiB'] == max(t['peak_MiB'] for t in times), 'Changed credit phase totals')
    return dict(**phases, rollout_and_credit_s=phases['rollout_s'] + phases['credit_s'],
                reused_rounds=reused, peak_MiB=row['peak_MiB'])


def arm(files, i, mode, row, hashes, args, pins, rounds):
    folder = f'{args[2]}/{i}'
    config = json.loads(files[f'{i}/args.json'])
    actor = mode in ('stock', 'actor')
    bench = learner_bench(args)
    credit = actor or bench is not None or mode in ('serial', 'overlap')
    padded = credit or mode == 'padding'
    require(config.pop('overlap_credit', False) is (actor or bench is not None or mode == 'overlap'), 'Changed credit treatment')
    if credit:
        require(config['audit_workers'] == 12 and config['batch'] == 1024 and config['length'] == 16
                and all(config[k] is True for k in ('bf16', 'cuda_graphs', 'compact_graphs', 'resident',
                                                   'packed_rollout', 'defer_hashes')), 'Changed credit settings')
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
        if credit:
            proof['checkpoint'] = sha
            proof['recovery_traces'] = {suffix: digest(files[key + suffix])
                                        for suffix in ('.provisional.json', '.disputed.json')
                                        if key + suffix in files}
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
    if credit:
        from selfplay_cost import check_epochs, cost
        cost(row, *check_epochs(log, 2), 2)
        if bench is not None:
            from actor_meter import batch_cost
            observed = bench.evidence(log, mode, ROUNDS, True)
            require(all(row[k] == v for k, v in observed.items() if k != 'early_credit_s')
                    and same_time(row['staging_ppo_s'], full['staging_s'] + full['ppo_s']),
                    'Changed learner observations or training time')
            result.update(observed)
            result['batch_cost'] = batch_cost(observed['actor']['bands'])
            for j, proof in enumerate(evidence):
                proof['graph_activity'] = observed['graph_activity'][j]
                proof['reused_credit'] = times[j]['reused_credit']
        elif actor:
            from actor_meter import batch_cost, graph_activity, measurements
            result['actor'] = measurements(log, mode, ROUNDS)
            require(result['actor'] == row['actor'], 'Changed actor measurements')
            result['batch_cost'] = batch_cost(result['actor']['bands'])
            result['graph_activity'] = graph_activity(log, ROUNDS)
            for proof, counts in zip(evidence, result['graph_activity'], strict=True):
                proof['graph_activity'] = counts
            # The submission only aggregates speculative timing on credit
            # comparisons. Both collection modes use the overlap schedule.
            row = dict(row, early_credit_s=sum(t['early_credit_s'] for t in times),
                       reused_rounds=sum(t['reused_credit'] for t in times))
        result['phases'] = credit_times('overlap' if actor or bench is not None else mode, row, times, verified)
    return result, config, evidence


def report(attempt, controller, *, load=False):
    root = attempt.parent
    plan = json.loads((root / 'jobs.json').read_bytes())
    lanes = json.loads((root / 'lanes.json').read_bytes())
    actor = any('--actor-order' in j['args'] for j in plan['jobs'])
    segment = any('--segment-order' in j['args'] for j in plan['jobs'])
    credit = any('--credit-order' in j['args'] for j in plan['jobs'])
    prefill = any('--prefill-order' in j['args'] for j in plan['jobs'])
    combined = any('--combined-order' in j['args'] for j in plan['jobs'])
    menu = any('--menu-order' in j['args'] for j in plan['jobs'])
    referee = any('--referee-order' in j['args'] for j in plan['jobs'])
    socket = any('--socket-order' in j['args'] for j in plan['jobs'])
    early = any('--early-order' in j['args'] for j in plan['jobs'])
    learner = segment or prefill or combined or menu or referee or socket or early
    if early:
        from menu_plan import EARLY_LAUNCH, EARLY_ORDERS, EARLY_PLAN
        prefix, flag, orders = 'early', '--early-order', EARLY_ORDERS
        expected, launch = ('cloud-early-e341', EARLY_PLAN), EARLY_LAUNCH
    elif socket:
        from menu_plan import SOCKET_LAUNCH, SOCKET_ORDERS, SOCKET_PLAN
        prefix, flag, orders = 'socket', '--socket-order', SOCKET_ORDERS
        expected, launch = ('cloud-socket-e331', SOCKET_PLAN), SOCKET_LAUNCH
    elif referee:
        from menu_plan import REFEREE_LAUNCH, REFEREE_ORDERS, REFEREE_PLAN
        prefix, flag, orders = 'referee', '--referee-order', REFEREE_ORDERS
        expected, launch = ('cloud-referee-e310', REFEREE_PLAN), REFEREE_LAUNCH
    elif menu:
        from menu_plan import MENU_LAUNCH, MENU_ORDERS, MENU_PLAN
        prefix, flag, orders = 'menu', '--menu-order', MENU_ORDERS
        expected, launch = ('cloud-menu-e300', MENU_PLAN), MENU_LAUNCH
    elif combined:
        prefix, flag, orders = 'combined', '--combined-order', COMBINED_ORDERS
        expected, launch = ('cloud-combined-e289', COMBINED_PLAN), COMBINED_LAUNCH
    elif prefill:
        prefix, flag, orders = 'prefill', '--prefill-order', PREFILL_ORDERS
        expected, launch = ('cloud-prefill-e248', PREFILL_PLAN), PREFILL_LAUNCH
    elif segment:
        prefix, flag, orders = 'segment', '--segment-order', SEGMENT_ORDERS
        expected, launch = ('cloud-segment-e245', SEGMENT_PLAN), SEGMENT_LAUNCH
    elif actor:
        prefix, flag, orders = 'actor', '--actor-order', ACTOR_ORDERS
        expected, launch = ('cloud-actor-e199b', ACTOR_PLAN), ACTOR_LAUNCH
    elif credit:
        prefix, flag, orders = 'credit', '--credit-order', CREDIT_ORDERS
        expected, launch = ('cloud-credit-e129', CREDIT_PLAN), CREDIT_LAUNCH
    else:
        prefix, flag, orders = 'padding', '--pair', ORDERS
        expected, launch = ('cloud-padding-e124', PADDING_PLAN), PADDING_LAUNCH
    if learner or actor or credit or load:
        from index_replicates import fingerprint, receipts as pinned_receipts
        inputs = [plan, lanes, json.loads((root / 'files.json').read_bytes())]
        require((root.name, fingerprint(inputs)) == expected, 'Unexpected benchmark jobs, lanes or inputs')
    jobs = []
    for lane in lanes:
        job, = [j for j in plan['jobs'] if j['name'] in lane and flag in j['args']]
        jobs.append(job)
    names = [j['name'] for j in jobs]
    require(len(names) == len(set(names)) == 2 and all(re.fullmatch(prefix + '-[a-z]-scratch', n) for n in names),
            'Expected two Scratch pair jobs')
    if learner or actor or credit or load:
        hashes = pinned_receipts(controller, attempt, launch, names)
        starts = set(names)
    else:
        hashes, starts = receipts(controller, attempt, names)
    devices, clocks = [], []
    for slot, job in enumerate(jobs):
        name, args = job['name'], job['args']
        pair = option(args, flag)
        require(pair in orders and args[0].endswith('/submission_bench.py')
                and job['outputs'] == [args[2]] and args[2] == '.neural/' + name
                and option(args, '--lane') == 'scratch' and option(args, '--seed') == str(SEED)
                and '--catalogue-padding' in args and '--transfer' in args, name + ' plan')
        normalized = args[:2] + args[3:]
        normalized[normalized.index(flag) + 1] = 'both'
        if slot == 0:
            command = normalized
            pins, rounds = registrations(root, plan, args)
        else:
            require(command == normalized and devices[0]['pair'] != pair, 'Expected opposing matched commands')
        stamps = {} if load else None
        files = read_files(attempt / (name + '.tar.gz'), hashes[name], prefix=args[2] + '/', stamps=stamps)
        comparison = json.loads(files['comparison.json'])
        require(all(comparison[k] == v for k, v in pins.items()) and comparison['lane'] == 'scratch'
                and comparison['device'] == 'cuda' and comparison['games_per_run'] == ROUNDS * GAMES
                and comparison['seed'] == SEED and comparison['iterations'] == ROUNDS
                and comparison['pair'] == pair and len(comparison['runs']) == len(comparison['checkpoints']) == 2,
                name + ' comparison inputs')
        arms = []
        for i, mode in enumerate(orders[pair]):
            result, config, evidence = arm(files, i, mode, comparison['runs'][i],
                                           comparison['checkpoints'][i], args, pins, rounds)
            if not slot and not i:
                settings, reference = config, evidence
            require(config == settings, name + ' changed training controls')
            for j, proof in enumerate(evidence):
                for key, value in proof.items():
                    require(reference[j][key] == value, f'{name} {mode} round {j} changed {key}')
            if load:
                from native_load import capture
                clocks.append(capture(files, stamps, slot, i, result))
            if early or socket or referee:
                check_referee(result, 'referee' if early or socket else mode, inputs[2])
            arms.append(result)
        if learner:
            control_mode = 'no-prefill' if combined or menu or referee or socket or early else 'padding'
            first = arms[0]['mode'] == control_mode
        else:
            first = pair in ('dense-first', 'serial-first', 'stock-first')
        control, treatment = arms if first else reversed(arms)
        if learner:
            bench = learner_bench(args)
            bench.compare(control, treatment)
            if slot:
                bench.compare(devices[0]['arms'][0], arms[0])
                if segment or combined or menu:
                    previous, = [a for a in devices[0]['arms'] if a['mode'] == treatment['mode']]
                    key = 'menu_reads' if menu else 'catalogue_reads'
                    require(previous[key] == treatment[key], 'Changed ' + key + ' plan')
        elif actor:
            from actor_meter import compare
            compare(control['actor'], treatment['actor'])
            if slot:
                compare(devices[0]['arms'][0]['actor'], arms[0]['actor'])
        ratios = {k: control[k]['seconds'] / treatment[k]['seconds'] for k in ('cold', 'warm', 'iterations', 'process')}
        ratios['ppo'] = control['iterations']['ppo_s'] / treatment['iterations']['ppo_s']
        expected = dict(wall_s=ratios['process'], iterations_s=ratios['iterations'], ppo_s=ratios['ppo'])
        if learner:
            metric = ('no_prefill_over_early' if early else 'no_prefill_over_socket' if socket else
                      'no_prefill_over_referee' if referee else 'no_prefill_over_menu' if menu else
                      'no_prefill_over_combined' if combined else
                      'padding_over_no_prefill' if prefill else 'padding_over_segment')
            for window in ('warm', 'iterations'):
                a, b = control[window], treatment[window]
                ratios[window + '_staging_ppo'] = (a['staging_s'] + a['ppo_s']) / (b['staging_s'] + b['ppo_s'])
            expected['staging_ppo_s'] = ratios['iterations_staging_ppo']
        elif actor:
            ratios['native'] = control['phases']['native_s'] / treatment['phases']['native_s']
            expected['native_s'] = ratios['native']
            metric = 'stock_over_actor'
        else:
            metric = 'serial_over_overlap' if credit else 'baseline_over_padding'
        require(all(same_time(comparison[metric][k], v) for k, v in expected.items()),
                name + ' inconsistent ratios')
        key = metric if learner or credit or actor else 'dense_over_padding'
        devices.append(dict(slot=slot, job=name, started_here=name in starts, archive_sha256=hashes[name],
                            pair=pair, arms=arms, **{key: ratios}))
    scope = 'Monitor covers update interiors only.' if load else 'Launch overlap is unknown.'
    output = dict(note=NOTE + scope + ' Do not add device rates.',
                  pins=pins, seed=SEED, games=ROUNDS * GAMES, devices=devices,
                  rounds=[dict(seed=r['seed'], actions=p['actions'], storage=p['storage'])
                          for r, p in zip(rounds, reference)])
    if learner:
        check_learner_reference(output)
    if load:
        from native_load import measure
        output['load'] = measure(attempt / 'load.jsonl', clocks)
    return output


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
            if 'phases' in result:
                lines.append('  audit wait {audit_s:.2f}s   credit {credit_s:.2f}s   early {early_credit_s:.2f}s'
                             '   reused {reused_rounds}/4'.format(**result['phases']))
            if 'batch_cost' in result:
                for band, r in result['batch_cost'].items():
                    lines.append(f"  {band:16s} {r['batches']:,} calls, {r['neural_steps']:,} rows, "
                                 f"{r['timed_s']:.3f}s timed, {r['inference_s']:.3f}s inference incl. sync")
        if LEARNER_LABELS.keys() & device.keys():
            key, = LEARNER_LABELS.keys() & device.keys()
            label = LEARNER_LABELS[key]
            lines.append('  staging and PPO ratios   full {iterations_staging_ppo:.3f}   warm {warm_staging_ppo:.3f}'
                         .format(**device[key]))
        elif 'stock_over_actor' in device:
            label, key = 'Stock/actor', 'stock_over_actor'
            lines.append(f"  primary collection ratio {device[key]['native']:.3f}")
        elif 'serial_over_overlap' in device:
            label, key = 'Serial/overlap', 'serial_over_overlap'
        else:
            label, key = 'Dense/padding', 'dense_over_padding'
        lines.append(label + ' time ratios   cold {cold:.3f}   warm {warm:.3f}   process {process:.3f}'
                     .format(**device[key]))
    return '\n'.join(lines)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', required=True, type=Path)
    parser.add_argument('--json', action='store_true')
    parser.add_argument('--load', action='store_true', help='Include audited rollout and PPO telemetry in JSON')
    opts = parser.parse_args()
    if opts.load and not opts.json:
        parser.error('Use --load with --json')
    try:
        result = report(opts.attempt, opts.controller, load=opts.load)
    except (ValueError, KeyError, TypeError, IndexError, OSError, EOFError, tarfile.TarError, zipfile.BadZipFile) as exc:
        parser.error(f'Invalid or incomplete benchmark: {exc}')
    print(json.dumps(result, indent=2, allow_nan=False) if opts.json else render(result))
