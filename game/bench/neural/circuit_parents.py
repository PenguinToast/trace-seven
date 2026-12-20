"""E851. Carry each of four E849 policies and its own optimizer to a 240-update stream.

On the operator, seal(attempt) returns canonical manifest bytes and the original
checkpoint bytes, indexed by destination job and lane. Bind the manifest digest
in the new launch. No Torch imports or checkpoint loading on this path.

On the worker, decode(raw, trusted_sha256) returns parents[job][lane]. Call
admit(parent, job, lane, payload) before loading those same bytes and restore()
after constructing the optimizer. Local counters start anew. Adam ages continue.
"""
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import tarfile


BASE = 3e-6
PROFILE = 'manual-compact-9-pass'
PLAN = 'b2384b3e49e343f2fac7e23d7b412395f09ff4401efac29d81e34be2d83bb815'
LAUNCH = '2e34fcf271ea9e14cef124e782a4cbaf9b1b8de2d5a30a01874689fb78356480'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
LANES = ('lane0', 'lane1')
# Digests of the E849 warm_rate records, including the E712 ancestor, E849
# seed and workload. The learner does not need to import the operator plan.
ORIGINS = {
    'circuit-a': ('d18db1a65ab9e59152f0b4962f23b978e79ccf5fd04062c7c1ce3b07efdea5ca',
                  '2d01e2c413a21300bb5244a177d499c95748247ace78286c5f080120535761ea'),
    'circuit-b': ('aa6f6444017c0aab6afe61675bbfadf22073d9d614dfce77f3967f0f951d6b76',
                  '2daadaa102fabbfee17586d605e1d7a148e7a327d8ed8a8217afbae60ad00ab1'),
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def canonical(data):
    return json.dumps(data, allow_nan=False, sort_keys=True, separators=(',', ':')).encode()


def digest(raw):
    return sha256(raw).hexdigest()


def _hash(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value)


def _check(parent, job, lane):
    require(job in ORIGINS and lane in LANES and isinstance(parent, dict), 'Unknown circuit parent')
    slot = LANES.index(lane)
    origin = parent.get('origin')
    require(digest(canonical(origin)) == ORIGINS[job][slot], 'Swapped E849 source or lineage')
    require(parent.get('job') == 'frontier-'+job[-1] and type(parent.get('lane')) is int and parent['lane'] == slot
            and parent.get('initial') == origin['parent']['checkpoint'] and parent.get('worker') == WORKER
            and parent.get('workload') == origin['workload'] and parent.get('seed') == origin['seed']
            and parent.get('update') == 40 and type(parent.get('adam_steps')) is int
            and parent['adam_steps'] > origin['parent']['adam_steps'] and _hash(parent.get('archive'))
            and _hash(parent.get('checkpoint')), 'Changed E849 parent assignment')


def decode(raw, trusted_sha256):
    """The expected digest must come from the E851 launch, outside this document."""
    require(_hash(trusted_sha256) and digest(raw) == trusted_sha256, 'Unverified circuit manifest')
    doc = json.loads(raw)
    require(raw == canonical(doc) and doc.get('version') == 1 and doc.get('updates') == 240
            and doc.get('plan') == PLAN and doc.get('launch') == LAUNCH and _hash(doc.get('report'))
            and isinstance(doc.get('parents'), dict) and doc['parents'].keys() == ORIGINS.keys(),
            'Wrong E851 manifest or missing job')
    parents = doc['parents']
    for job, pair in parents.items():
        require(isinstance(pair, dict) and set(pair) == set(LANES), 'Missing lane')
        for lane, parent in pair.items():
            _check(parent, job, lane)
        require(pair['lane0']['archive'] == pair['lane1']['archive'], 'Mixed terminal archives')
    all_four = [p for pair in parents.values() for p in pair.values()]
    require(len({p['archive'] for p in all_four}) == 2
            and len({p[k] for k in ('checkpoint', 'initial') for p in all_four}) == 6,
            'Repeated archive, ancestor or endpoint')
    return parents


def admit(parent, job, lane, payload):
    _check(parent, job, lane)
    require(0 < len(payload) <= 64 << 20 and digest(payload) == parent['checkpoint'],
            'Changed or swapped E849 checkpoint')
    return parent


def _extract(path, job, pair):
    source = pair['lane0']['job']
    paths = {f'.neural/{source}/{lane}/0039.pt': lane for lane in LANES}
    blobs = {}
    require(path.is_file() and path.resolve(strict=True) == path.absolute(), 'Invalid E849 archive path')
    with path.open('rb') as stream:
        require(file_digest(stream, 'sha256').hexdigest() == pair['lane0']['archive'], 'Changed E849 archive')
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode='r|gz') as archive:
            for m in archive:
                if m.name not in paths:
                    continue
                lane = paths[m.name]
                require(lane not in blobs and m.isfile() and 0 < m.size <= 64 << 20, 'Invalid E849 endpoint')
                blobs[lane] = archive.extractfile(m).read()
                admit(pair[lane], job, lane, blobs[lane])
    require(set(blobs) == set(LANES), 'Missing physical E849 endpoint')
    return blobs


def seal(attempt):
    """Authenticate the complete terminal report before extracting either archive."""
    import frontier_results
    import heads_replicates
    attempt = Path(attempt)
    plan, protocol = frontier_results.plan, frontier_results.protocol()
    require(protocol.manifest == PLAN and protocol.launch == LAUNCH and plan.SCRIPTS['native.py'] == WORKER
            and attempt.parent.resolve(strict=True) == plan.TARGET.resolve(strict=True)
            and attempt.resolve(strict=True) == attempt.absolute(), 'Wrong E849 attempt')
    receipts = heads_replicates.receipts(attempt/'campaign.log', attempt, study=protocol)
    report = frontier_results.report(attempt)
    parents = {}
    for i, (job, device) in enumerate(zip(ORIGINS, report['devices'], strict=True)):
        source = 'frontier-'+job[-1]
        require(device['slot'] == i and device['job'] == source and device['initial'] == plan.PARENTS[source]
                and tuple(device['seeds']) == plan.SEEDS[source] and device['archive'] == receipts[source]
                and set(device['endpoints']) == set(LANES), 'Wrong E849 terminal device')
        pair = parents[job] = {}
        for slot, lane in enumerate(LANES):
            seed = device['seeds'][slot]
            workload = plan.WORKLOADS[f'{source}-{slot}']
            origin = plan.adapter.assignment(seed, lane, workload)
            stats = device['detail']['training'][lane]
            ages = stats['adam_steps']
            pin = device['endpoints'][lane]
            require(stats['lane'] == lane and stats['seed'] == seed
                    and ages['0'] == origin['parent']['adam_steps'] < ages['16'] < ages['40']
                    and pin == device['window']['measured'][lane+'/0039.pt'], 'Wrong optimizer age or terminal pin')
            pair[lane] = dict(job=source, lane=slot, seed=seed, workload=workload, origin=origin, update=40,
                              adam_steps=ages['40'], archive=device['archive'], worker=WORKER,
                              initial=device['initial'], checkpoint=pin)
    raw = canonical(dict(version=1, updates=240, plan=PLAN, launch=LAUNCH, report=digest(canonical(report)),
                         parents=parents))
    decode(raw, digest(raw))
    blobs = {job: _extract(attempt/(pair['lane0']['job']+'.tar.gz'), job, pair) for job, pair in parents.items()}
    return raw, blobs


def restore(model, opt, state, args, record):
    """Import every fresh AdamW moment. The existing queue owns mid-run restores."""
    from native_resume import _names, _optimizer
    parent, rate = record['parent'], record['rate']
    root, lane = args.output.parent, args.output.name
    _check(parent, root.name, lane)
    expected = root/'scratch.pt' if lane == 'lane0' else Path('.neural/study')/root.name/'lane1.pt'
    meta = state['metadata']
    require(record['seed'] == args.seed and args.checkpoint == expected and rate == args.lr
            and rate in (BASE, 2*BASE) and len(opt.param_groups) == 1 and opt.param_groups[0]['lr'] == rate
            and state['schema'] == model.spec and state['config'] == model.config
            and meta['teacher_free'] is True and meta['profile'] == PROFILE
            and meta['ppo_no_prefill'] is True and meta['catalogue_padding'] is True, 'Wrong circuit policy')
    slots = state['optimizer']['state']
    groups = state['optimizer']['param_groups']
    if meta['source'] == str(args.checkpoint):
        require(meta['warm_rate'] == record and 0 < state['step'] < args.iterations*2 and state['step'] % 2 == 0
                and len(groups) == 1 and groups[0]['lr'] == rate
                and meta['games'] == state['step']//2 * (2 if args.device == 'cpu' else 432),
                'Wrong circuit restart')
        return
    require(meta['source'] == '.neural/'+parent['job']+'/scratch.pt' and meta['warm_rate'] == parent['origin']
            and state['step'] == 80 and meta['games'] == 17280, 'Wrong E849 endpoint metadata')
    names = _names(model, opt)
    params = dict(model.named_parameters())
    require(names == [list(params)] and [k for k in state['model'] if k in params] == names[0]
            and len(groups) == 1 and groups[0]['lr'] == BASE
            and slots and all(s['step'].item() == parent['adam_steps'] for s in slots.values()),
            'Changed E849 optimizer age, rate or parameter order')
    # Validate every other group setting and every moment using the native
    # restore. Keep the original checkpoint group intact, including fused.
    group = dict(groups[0], lr=rate)
    saved = dict(state, optimizer=dict(state['optimizer'], param_groups=[group]))
    _optimizer(saved, model, opt, names, True)
