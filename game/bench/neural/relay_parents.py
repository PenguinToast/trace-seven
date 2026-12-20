"""E859. Continue four independent streams at their verified E851 endpoints.

Only the trusted operator calls seal. No weights are deserialized there.
The worker checks each checkpoint's bytes before loading it. At restore
it also checks the embedded ancestry and exact cumulative AdamW age.
"""
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import tarfile


BASE = 3e-6
PROFILE = 'manual-compact-9-pass'
PLAN = '9d7193dcf2fc14a4d45f833f7a90f449f6d3607ca413f91800373201f627318c'
LAUNCH = 'e3255095745e6a41dcd809eb59c2c12a3a0c78550c72a1f8c7367190d0a6e3b0'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
LANES = ('lane0', 'lane1')
ROUNDS = 240
# digest(canonical(lineage(course, job, lane))) for the signed E851 course.
# Every entry commits to its own starting weights, prior assignments,
# learning rate, registrations, chance stream and initial optimizer age.
ORIGINS = {
    'relay-a': ('2255928d2e8e9906c00bb4dd8e3aa4c404389cd6cde9f22230f042def3f59f49',
                '746d663b39ab9ce4a0701f6814e5a9924444bb9abb78ab1967144578f1d526da'),
    'relay-b': ('ebd69e70015a83736fc82d3c6512b8a5b41528afac3877897485e9301feb686f',
                '37928f86dc76706f9e1f5c16c33db9ada7b8bc8f5b18167569efbb3b55bf8242'),
}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def digest(raw):
    return sha256(raw).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, allow_nan=False, separators=(',', ':')).encode()


def _hash(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def lineage(course, job, lane):
    """Bind the exact E851 assignment without nesting every earlier manifest."""
    import circuit_rule as rule
    require(job in ORIGINS and lane in LANES, 'Unknown relay assignment')
    source, slot = 'circuit-'+job[-1], LANES.index(lane)
    seed, workload = rule.SEEDS[source][slot], rule.WORKLOADS[f'{source}-{slot}']
    origin = course.assignment(seed, lane, workload)
    start = origin['parent']
    return dict(job=source, lane=slot, seed=seed, workload=workload, worker=WORKER, update=ROUNDS,
                initial=start['checkpoint'], initial_steps=start['adam_steps'], rate=origin['rate'],
                origin=digest(canonical(origin)))


def _check(parent, job, lane):
    require(job in ORIGINS and lane in LANES and type(parent) is dict, 'Unknown relay assignment')
    origin = {k: v for k, v in parent.items() if k not in ('archive', 'checkpoint', 'adam_steps')}
    require(digest(canonical(origin)) == ORIGINS[job][LANES.index(lane)], 'Wrong E851 lineage')
    require(_hash(parent.get('archive')) and _hash(parent.get('checkpoint'))
            and type(parent.get('adam_steps')) is int
            and parent['adam_steps'] >= parent['initial_steps'] + 2*ROUNDS, 'Incomplete E851 endpoint')


def decode(raw, trusted_sha256):
    """The trusted digest comes from the new package, outside the manifest."""
    require(_hash(trusted_sha256) and digest(raw) == trusted_sha256, 'Unverified relay manifest')
    doc = json.loads(raw)
    require(type(doc) is dict and raw == canonical(doc) and doc.get('version') == 1
            and doc.get('updates') == ROUNDS and doc.get('plan') == PLAN and doc.get('launch') == LAUNCH
            and _hash(doc.get('report')) and type(doc.get('parents')) is dict
            and doc['parents'].keys() == ORIGINS.keys(), 'Wrong relay manifest')
    parents = doc['parents']
    for job, pair in parents.items():
        require(type(pair) is dict and set(pair) == set(LANES), 'Missing relay lane')
        for lane, parent in pair.items():
            _check(parent, job, lane)
        require(pair['lane0']['archive'] == pair['lane1']['archive'], 'Mixed E851 terminal archives')
    streams = [p for pair in parents.values() for p in pair.values()]
    require(len({p['archive'] for p in streams}) == 2
            and len({p[k] for p in streams for k in ('initial', 'checkpoint')}) == 8,
            'Repeated E851 archive, start or endpoint')
    return parents


def admit(parent, job, lane, payload):
    _check(parent, job, lane)
    require(0 < len(payload) <= 64 << 20 and digest(payload) == parent['checkpoint'],
            'Changed or swapped E851 checkpoint')
    return parent


def _extract(path, job, pair):
    """Only read the two terminal files from the same authenticated stream."""
    require(path.is_file() and path.resolve(strict=True) == path.absolute(), 'Invalid E851 archive path')
    paths = {f".neural/{p['job']}/{lane}/{ROUNDS-1:04d}.pt": lane for lane, p in pair.items()}
    blobs = {}
    with path.open('rb') as stream:
        require(file_digest(stream, 'sha256').hexdigest() == pair['lane0']['archive'], 'Changed E851 archive')
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode='r|gz') as archive:
            for member in archive:
                if member.name not in paths:
                    continue
                lane = paths[member.name]
                require(lane not in blobs and member.isfile() and 0 < member.size <= 64 << 20,
                        'Invalid E851 endpoint')
                blobs[lane] = archive.extractfile(member).read()
                admit(pair[lane], job, lane, blobs[lane])
    require(set(blobs) == set(LANES), 'Missing E851 endpoint')
    return blobs


def seal(attempt):
    """Both terminal receipts and the full audit are required before extraction."""
    import circuit_results as results
    attempt = Path(attempt)
    study = results.protocol()
    root = results.plan.TARGET
    require(study.manifest == PLAN and study.launch == LAUNCH and study.rounds == ROUNDS
            and attempt.resolve(strict=True) == attempt.absolute()
            and attempt.parent.resolve() == root.resolve(strict=True), 'Wrong E851 attempt')
    receipts = results.heads.receipts(attempt/'campaign.log', attempt, study=study)
    report = results.report(attempt)
    _, course, pins = results.plan._sealed(root)
    require(pins['native.py'] == WORKER and report['games'] == 4*ROUNDS*432, 'Wrong E851 terminal')
    parents = {}
    for i, (job, device) in enumerate(zip(ORIGINS, report['devices'], strict=True)):
        name = 'circuit-'+job[-1]
        require(device['slot'] == i and device['job'] == name and device['archive'] == receipts[name]
                and set(device['training']) == set(device['endpoints']) == set(LANES)
                and device['games'] == 2*ROUNDS*432, 'Wrong E851 device')
        pair = parents[job] = {}
        for lane in LANES:
            base = lineage(course, job, lane)
            stats = device['training'][lane]
            require(stats['seed'] == base['seed'] and stats['parent'] == base['initial']
                    and stats['rate'] == base['rate'] and stats['updates'] == ROUNDS
                    and stats['games'] == ROUNDS*432 and stats['epochs'] == 2, 'Changed E851 lane')
            pair[lane] = dict(base, adam_steps=stats['steps'], archive=device['archive'],
                              checkpoint=device['endpoints'][lane])
    raw = canonical(dict(version=1, updates=ROUNDS, plan=PLAN, launch=LAUNCH,
                         report=digest(canonical(report)), parents=parents))
    decode(raw, digest(raw))
    return raw, {job: _extract(attempt/(pair['lane0']['job']+'.tar.gz'), job, pair)
                 for job, pair in parents.items()}


def _source(job, lane):
    return f'.neural/{job}/scratch.pt' if lane == 'lane0' else f'.neural/study/{job}/lane1.pt'


def restore(model, opt, state, args, record):
    """Keep all moments. The queue separately checks accumulated steps on restart."""
    from native_resume import _names, _optimizer
    job, lane = args.output.parent.name, args.output.name
    parent, rate = record['parent'], record['rate']
    _check(parent, job, lane)
    meta, saved = state['metadata'], state['optimizer']
    groups, slots = saved['param_groups'], saved['state']
    expected = _source(job, lane)
    require(record['seed'] == args.seed and args.checkpoint.as_posix() == expected
            and rate == args.lr and rate in (BASE, 2*BASE)
            and len(opt.param_groups) == len(groups) == 1 and opt.param_groups[0]['lr'] == rate
            and state['schema'] == model.spec and state['config'] == model.config
            and meta['teacher_free'] is True and meta['profile'] == PROFILE
            and meta['ppo_no_prefill'] is True and meta['catalogue_padding'] is True
            and type(meta['games']) is int and type(state['step']) is int, 'Wrong relay policy')
    source = meta['source'].replace('\\', '/')
    if source == expected:
        require(meta['warm_rate'] == record and 0 < state['step'] < args.iterations*2 and state['step'] % 2 == 0
                and groups[0]['lr'] == rate and meta['games'] == state['step']//2 * (2 if args.device == 'cpu' else 432),
                'Wrong relay restart')
        return
    require(source == _source(parent['job'], lane) and digest(canonical(meta['warm_rate'])) == parent['origin']
            and state['step'] == ROUNDS*2 and meta['games'] == ROUNDS*432, 'Wrong E851 endpoint metadata')
    names = _names(model, opt)
    params = dict(model.named_parameters())
    require(names == [list(params)] and [k for k in state['model'] if k in params] == names[0]
            and groups[0]['lr'] == parent['rate'] and slots
            and all(s['step'].item() == parent['adam_steps'] for s in slots.values()),
            'Changed E851 optimizer age, rate or order')
    # The portable native restore adjusts the fused flag. Keep the archived
    # group immutable and permit only the scheduled destination learning rate.
    handoff = dict(saved, param_groups=[dict(groups[0], lr=rate)])
    _optimizer(dict(state, optimizer=handoff), model, opt, names, True)
