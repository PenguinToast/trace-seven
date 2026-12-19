"""E470 post-run receipts. Compare row['match'] per slot and iteration.

No torch or pickle. Only the byte contents of ordered tensor stores are
compared, not scalar metadata, tensor names or shapes in data.pkl. Check
the packaged worker pins and the joint duplex clock separately.
"""
from hashlib import sha256
import json
import math
from pathlib import Path
import re
from zipfile import ZipFile, ZIP_STORED

import ordered_actor
import ordered_submit


def _require(ok, reason):
    if not ok:
        raise ValueError('Integrated evidence: '+reason)


def _digest(value):
    return sha256(json.dumps(value, allow_nan=False, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def _bytes(path):
    _require(not path.is_symlink() and path.is_file(), 'expected regular '+path.name)
    return path.read_bytes()


def _tensors(raw, *, gpu):
    """Same storage digest as dual_pair_report, restricted to the E428 model."""
    from io import BytesIO
    with ZipFile(BytesIO(raw)) as z:
        names = set(z.namelist())
        _require(len(names) == len(z.infolist()) < 512 and
                 all(i.compress_type == ZIP_STORED for i in z.infolist()) and
                 sum(i.file_size for i in z.infolist()) <= len(raw), 'invalid checkpoint ZIP')
        index, = [k for k in names if k.endswith('/data.pkl')]
        root = index.removesuffix('data.pkl')
        # The four GRU parameters occupy one cuDNN backing store on E428
        # CUDA, four on CPU. Both have 104 parameters and 300 AdamW tensors.
        stores = (101 if gpu else 104) + 300
        keys = [root+'data/'+str(i) for i in range(stores)]
        _require({k for k in names if k.startswith(root+'data/')} == set(keys)
                 and z.read(root+'byteorder') == b'little', 'unexpected tensor stores')
        h = sha256()
        for key in keys:
            h.update(sha256(z.read(key)).digest())
        return h.hexdigest()


def _read_round(folder, i, files, args_sha, gpu):
    base = f'{i:04d}'
    required = {'.json', '.choices.json', '.audit.json', '.pt'}
    allowed = required | {'.provisional.json', '.disputed.json', '.disputes.json',
                          '.retry.json', '.referee.json'}
    found = {p.name[len(base):] for p in folder.glob(base+'.*')
             if p.suffix in ('.pt', '.json') and p.name != base+'.ready.json'}
    _require(required <= found <= allowed, 'missing or unexpected round files')
    hashes, data = {'args.json': args_sha}, {}
    for ext in sorted(found):
        raw = _bytes(folder/(base+ext))
        key = base+ext if ext in ('.retry.json', '.referee.json') else ext
        hashes[key] = sha256(raw).hexdigest()
        if ext == '.pt':
            data['tensors'] = _tensors(raw, gpu=gpu)
        elif ext in required:
            data[ext] = json.loads(raw)
    _require(files == hashes, 'changed committed files')
    return data


def _count(n):
    return type(n) is int and n >= 0


def _match(data, marker, spec, args, i):
    log, files, identity = (marker[k] for k in ('log', 'files', 'identity'))
    update = log[-4]
    games = spec['games']
    expected = dict(spec, parallel=args['parallel'], forced_passes=True, live_ice=True,
                    subroutines=True, captions=True, access_links=True, current_links=True,
                    run_history=True, mode='policy', warmup=0)
    # Registration order, even within each deck, participates in the shuffle.
    _require(json.dumps(expected) == json.dumps(data['.json']), 'changed ordered schedule')
    checked = data['.audit.json'].pop('checked')
    actions = data['.choices.json']
    audit = log[0]
    _require(audit == dict(data['.audit.json'], verified=games) and audit['streamed'] is True
             and len(actions) == len(checked) == games and update['games'] == games
             and update['iteration'] == i and update['teacher_free'] is True, 'incomplete audit')
    for deal, (row, tape) in enumerate(zip(checked, actions, strict=True)):
        _require(row['deal'] == deal and row['winner'] in ('corp', 'runner')
                 and re.fullmatch('[a-f0-9]{64}', row['digest']) and _count(row['passes'])
                 and _count(row['steps']) and type(tape) is list and all(map(_count, tape))
                 and row['steps']-row['passes'] == len(tape) > 0, 'bad TS transcript')
    for tag in ('replayed', 'disputed'):
        ids = audit[tag]
        _require(ids == sorted(set(ids)) and all(_count(j) and j < games for j in ids),
                 'invalid recovery IDs')
    retry = set(audit['replayed']) - set(audit['disputed'])
    _require(set(audit['disputed']) <= set(audit['replayed'])
             and bool(retry) == ('.provisional.json' in files) == (f'{i:04d}.retry.json' in files)
             and bool(audit['disputed']) == ('.disputed.json' in files)
             == ('.disputes.json' in files) == (f'{i:04d}.referee.json' in files),
             'inconsistent repair evidence')
    steps = sum(map(len, actions))
    decisions = update['decisions']
    ppo = [r['ppo'] for r in log[-3:-1]]
    _require(_count(decisions) and 0 < decisions <= steps
             and update['forced_passes'] == sum(r['passes'] for r in checked)
             and update['corp_wins'] == sum(r['winner'] == 'corp' for r in checked)
             and all(re.fullmatch('[a-f0-9]{64}', update[k]) for k in ('rollout_sha256', 'behavior_sha256'))
             and all(p['steps'] == steps and p['choices'] == decisions and
                     all(type(p[k]) in (int, float) and math.isfinite(p[k]) for k in
                         ('policy_loss', 'value_mse', 'entropy', 'change_loss', 'behavior_kl', 'clip_fraction'))
                     for p in ppo), 'inconsistent learner population or metrics')
    return dict(initial=identity['initial'], workload=identity['workload'], input=files['.json'],
                actions=files['.choices.json'], checked=_digest(checked), rollout=update['rollout_sha256'],
                behavior=update['behavior_sha256'], ppo=ppo, tensors=data['tensors'],
                rng=_digest([marker[k] for k in ('shuffle', 'cpu', 'cuda')]), games=games, steps=steps,
                decisions=decisions, corp_wins=update['corp_wins'], forced_passes=update['forced_passes'])


def evidence(folder: Path, slot: int, rounds: int, mode: str) -> dict:
    """Return comparable accepted evidence, measured times and genuine dispatch per update."""
    _require(_count(slot) and slot < 2 and _count(rounds) and rounds > 0
             and mode in ('stock', 'actor', 'submit', 'both') and not folder.is_symlink()
             and folder.name == 'lane'+str(slot), 'invalid lane')
    actor, queued = mode in ('actor', 'both'), mode in ('submit', 'both')
    root = folder.parent
    workload = _bytes(root/(folder.name+'-workload.json'))
    specs = json.loads(workload)['rounds']
    initial = sha256(_bytes(root/'scratch.pt')).hexdigest()
    experiment = sha256(_bytes(root/'experiment.json')).hexdigest()
    args_raw = _bytes(folder/'args.json')
    args = json.loads(args_raw)
    gpu = args['device'] == 'cuda'
    _require(args['iterations'] == rounds == len(specs) and args['epochs'] == 2
             and args['profile'] == 'manual-compact-9-pass' and args['batch'] == 1024
             and args['checkpoint_sha256'] == initial and args['workload_sha256'] == sha256(workload).hexdigest()
             and args.get('ordered_actor', False) is actor and args.get('queued_ppo', False) is queued
             and args['device'] in ('cpu', 'cuda') and (gpu or not actor)
             and all(args[k] is gpu for k in ('bf16', 'cuda_graphs', 'compact_graphs'))
             and not args.get('joint_recovery') and sorted(p.name for p in folder.glob('*.ready.json'))
             == [f'{i:04d}.ready.json' for i in range(rounds)], 'unexpected run settings or markers')
    updates, identity = [], None
    for i, spec in enumerate(specs):
        raw = _bytes(folder/f'{i:04d}.ready.json')
        marker = json.loads(raw)
        if identity is None:
            identity = marker['identity']
            _require(identity['initial'] == initial and identity['experiment'] == experiment
                     and identity['workload'] == args['workload_sha256']
                     and ('--ordered-actor' in identity['args']) is actor
                     and ('--queued-ppo' in identity['args']) is queued, 'wrong worker identity')
        _require(marker['identity'] == identity, 'identity changed between rounds')
        log = marker['log']
        submit = ordered_submit.verify(log, queued)
        proof = ordered_actor.verify(log, actor)
        data = _read_round(folder, i, marker['files'], sha256(args_raw).hexdigest(), gpu)
        match = _match(data, marker, spec, args, i)
        audit, timer = log[0], log[-1]
        _require(len(log) == 5+gpu and (not gpu or log[1]['oom'] == 0)
                 and len(timer['epochs_s']) == 2 and all(type(t) in (float, int) and math.isfinite(t)
                     and t >= 0 for t in (audit['native_s'], audit['recovery_s'], audit['audit_s'],
                                          timer['rollout_s'], timer['credit_s'], timer['staging_s'],
                                          *timer['epochs_s'], timer['save_s'], timer['total_s'], marker['wall_s']))
                 and timer['total_s'] > 0 and marker['wall_s'] > 0, 'invalid timings or graphs')
        timing = {k: v for k, v in timer.items() if not k.startswith('ordered_')}
        timing.update(wall_s=marker['wall_s'], native_s=audit['native_s'], audit_s=audit['audit_s'],
                      recovery_s=audit['recovery_s'], segment=marker['segment'])
        routes = dict(ordered_ppo=timer['ordered_ppo'], ordered_submit=submit, ordered_actor=proof,
                      graphs=log[1] if gpu else None, replayed=audit['replayed'], disputed=audit['disputed'])
        updates.append(dict(iteration=i, match=match, routes=routes, timing=timing,
                            checkpoint_sha256=marker['files']['.pt'], receipt_sha256=sha256(raw).hexdigest()))
    result = dict(slot=slot, mode=mode, updates=updates)
    json.dumps(result, allow_nan=False)
    return result
