"""Readback checks for the finished learn-e111 queue. Never deserialize worker models."""
import hashlib
import json
from pathlib import Path
import re
import tarfile


REQUIRED = ('.json', '.choices.json', '.audit.json', '.pt')
OPTIONAL = ('.provisional.json', '.disputed.json', '.disputes.json')
REPAIRS = ('.retry.json', '.referee.json', '.combined.json')


def _require(ok, context):
    if not ok:
        raise ValueError(f'Invalid handoff evidence: {context}')


def _read(path, root):
    """After cloud_queue.contents, hash in one pass and hold only small receipts."""
    hashes, docs = {}, {}
    remaining = 16 << 20
    with tarfile.open(path, 'r|gz') as tar:
        for member in tar:
            if not member.name.startswith(root + '/'):
                continue
            name = member.name[len(root) + 1:]
            _require(member.isreg() and not member.issparse() and name not in hashes, name)
            with tar.extractfile(member) as stream:
                if (name in ('experiment.json', 'queue.json', 'study.json', 'comparison.json')
                        or name.endswith(('/args.json', '.ready.json'))):
                    remaining -= member.size
                    _require(remaining >= 0 and member.size <= 1 << 20, name)
                    data = stream.read()
                    docs[name] = json.loads(data)
                    _require(isinstance(docs[name], dict), name)
                    hashes[name] = hashlib.sha256(data).hexdigest()
                else:
                    digest = hashlib.sha256()
                    for chunk in iter(lambda: stream.read(1 << 20), b''):
                        digest.update(chunk)
                    hashes[name] = digest.hexdigest()
    return hashes, docs


def _flag(args, flag):
    _require(args.count(flag) == 1, flag)
    return args[args.index(flag) + 1]


def _files(hashes, base):
    values = {ext: hashes[base + ext] for ext in REQUIRED}
    _require(hashlib.sha256(b'').hexdigest() not in values.values(), base)
    return values


def _submit(args, root, hashes, docs):
    """Submit B writes a comparison only after four matched, validated updates."""
    report = docs['comparison.json']
    _require(root == args[2] and report['lane'] == _flag(args, '--lane')
             and len(report['runs']) == 4 and report['games_per_run'] == 432, root)
    replicas = []
    for i, queued in enumerate((False, True, True, False)):
        run = report['runs'][i]
        config = docs[f'{i}/args.json']
        _require(run['queued'] is queued and run['games'] == report['games_per_run']
                 and config['output'] == f'{root}/{i}' and config['iterations'] == 1
                 and config.get('queued_ppo', False) is queued and config['resumable'] is True
                 and config['checkpoint'] == _flag(args, '--checkpoint')
                 and config['checkpoint_sha256'] == report['parent']
                 and config['workload'] == args[1] and config['workload_sha256'] == report['workload'],
                 f'{root}/{i}')
        replicas.append(_files(hashes, f'{i}/0000'))
    # The queued metadata changes the serialized checkpoint between A and B.
    for key in ('.json', '.choices.json'):
        _require(len({r[key] for r in replicas}) == 1, f'{root} matched {key}')
    for a, b in ((0, 3), (1, 2)):
        _require(replicas[a]['.pt'] == replicas[b]['.pt'], f'{root} checkpoints {a}/{b}')
    return 0


def _resume(row, base, i, lane):
    log = row['log']
    updates = [entry for entry in log if 'iteration' in entry]
    _require(len(updates) == 1 and updates[0]['iteration'] == i
             and updates[0]['teacher_free'] is (lane == 'scratch')
             and updates[0]['games'] == 432 and sum('ppo' in entry for entry in log) == 2
             and log[-1]['total_s'] > 0, base + ' round')
    for key in ('cpu', 'cuda'):
        state = row[key]
        _require(isinstance(state, list) and state and all(type(x) is int and 0 <= x < 256 for x in state),
                 base + ' ' + key)
    rng = row['shuffle']
    _require(rng['bit_generator'] == 'PCG64' and rng['has_uint32'] in (0, 1)
             and 0 <= rng['uinteger'] < 2**32 and rng['state']['inc'] % 2 == 1
             and all(type(rng['state'][k]) is int and 0 <= rng['state'][k] < 2**128
                     for k in ('state', 'inc')), base + ' shuffle')


def _trial(args, root, hashes, docs, markers):
    import queue_rate
    import queue_uncertainty

    rate = '--rate' in args
    shim = queue_rate if rate else queue_uncertainty
    lane = _flag(args, '--rate' if rate else '--uncertainty-gae')
    rounds = int(_flag(args, '--iterations'))
    arms = (dict(control=dict(lr=3e-6), higher=dict(lr=1e-5)) if rate
            else dict(control={}, uncertainty=dict(uncertainty_gae=True)))
    _require(root == args[1] and 0 < rounds <= 9999 and lane in ('scratch', 'imitation')
             and (not rate or lane == 'scratch'), root)
    _require(markers == {f'{arm}/{i:04d}.ready.json' for arm in arms for i in range(rounds)},
             root + ' arm/index coverage')
    queue, experiment, study = docs['queue.json'], docs['experiment.json'], docs['study.json']
    frozen = experiment['frozen']
    workload, initial = hashes['workload.json'], hashes[lane + '.pt']
    _require(queue['worker'] == shim.WORKER and queue['trial'] == shim.TRIAL
             and queue['args'] == args[1:] and queue['parent'] == frozen[lane]
             and queue['simulator'] == frozen['exe'] and queue['past'] == frozen['past']
             and experiment['transferred'][lane] == study['initial'] == initial
             and experiment['workload'] == study['workload'] == workload
             and study['lane'] == lane and study['treatments'] == arms, root + ' identity')
    for arm, treatment in arms.items():
        folder = root + '/' + arm
        settings = docs[arm + '/args.json']
        argv = docs[arm + '/0000.ready.json']['identity']['args']
        identity = dict(args=argv, worker=shim.WORKER, experiment=hashes['experiment.json'],
                        torch=queue['torch'], initial=initial, workload=workload)
        _require(argv[:2] == [root + '/workload.json', folder] == [settings['workload'], settings['output']]
                 and _flag(argv, '--checkpoint') == settings['checkpoint'] == root + '/' + lane + '.pt'
                 and settings['checkpoint_sha256'] == initial and settings['workload_sha256'] == workload
                 and int(_flag(argv, '--iterations')) == settings['iterations'] == rounds
                 and int(_flag(argv, '--epochs')) == settings['epochs'] == 2
                 and float(_flag(argv, '--lr')) == settings['lr'] == treatment.get('lr', experiment['rates'][lane])
                 and ('--uncertainty-gae' in argv) == settings.get('uncertainty_gae', False) == (arm == 'uncertainty')
                 and study['performance'][arm]['games'] == 432 * rounds, folder)
        for i in range(rounds):
            base = f'{arm}/{i:04d}'
            row = docs[base + '.ready.json']
            files = _files(hashes, base)
            files['args.json'] = hashes[arm + '/args.json']
            files.update({k: hashes[base + k] for k in OPTIONAL if base + k in hashes})
            files.update({f'{i:04d}' + k: hashes[base + k] for k in REPAIRS if base + k in hashes})
            _require(row['identity'] == identity and row['files'] == files, base + ' hashes')
            _resume(row, base, i, lane)
        if rate:
            _require(study['checkpoints'][arm] == hashes[f'{arm}/{rounds-1:04d}.pt'], folder + ' final')
    return len(markers)


def validate(path: Path, job: dict) -> int:
    """Check one restored learn-e111 terminal tar after contents(). Return committed round count."""
    try:
        args, root = job['args'], job['outputs'][0]
        hashes, docs = _read(path, root)
        markers = {name for name in docs if re.search(r'/\d+\.ready\.json$', name)}
        if args[0].endswith('/submission_bench.py'):
            _require(not markers, root)
            return _submit(args, root, hashes, docs)
        _require(args[0].endswith('/native_trial.py'), root)
        return _trial(args, root, hashes, docs, markers)
    except (KeyError, TypeError, IndexError, AttributeError, tarfile.TarError, EOFError, OSError) as exc:
        raise ValueError(f'Incomplete handoff evidence in {path.name}: {exc}') from exc
