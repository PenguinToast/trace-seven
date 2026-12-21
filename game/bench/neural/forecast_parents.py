"""E907. Fork the same lower-rate E900 optimizer twice on each device.

The operator alone seals two checked terminal archives. Worker-side trust
comes from the enclosing signed package and embedded manifest digest.
The frozen E859 modules remain unchanged.
"""
from hashlib import file_digest
import json
from pathlib import Path
import tarfile
from types import FunctionType

import relay_parents as prior
from relay_parents import BASE, LANES, PROFILE, ROUNDS, WORKER, canonical, digest, require, _hash

# Both pilot arms on a device descend from this one physical stream.
STREAMS = {
    'forecast-a': ('stride-a', 0, 1447, 'e5e5224c2dd365995c24f2376b59202c713e574b30309ffdb78033d3ecb41212'),
    'forecast-b': ('stride-b', 1, 1459, 'eeb2d2e64fd9df51221a740acff97864e71b7739fc0c64a16fbe42101068caf0'),
}


def lineage(course, job):
    name, slot, seed, workload = STREAMS[job]
    origin = course.assignment(seed, LANES[slot], workload)
    start = origin['parent']
    require(origin['rate'] == start['rate'] == BASE, 'Expected a lower-rate continuation')
    return dict(job=name, lane=slot, seed=seed, workload=workload, worker=WORKER, update=ROUNDS,
                initial=start['checkpoint'], initial_steps=start['adam_steps'], rate=BASE,
                origin=digest(canonical(origin)))


def _check(parent, job, lane=None):
    require(job in STREAMS and type(parent) is dict and (lane is None or lane in LANES),
            'Unknown forecast parent')
    name, slot, seed, workload = STREAMS[job]
    fixed = dict(job=name, lane=slot, seed=seed, workload=workload, worker=WORKER, update=ROUNDS, rate=BASE)
    hashes = {'initial', 'origin', 'archive', 'checkpoint'}
    require(set(parent) == fixed.keys() | hashes | {'initial_steps', 'adam_steps'}
            and canonical({k: parent[k] for k in fixed}) == canonical(fixed)
            and all(_hash(parent[k]) for k in hashes)
            and type(parent['initial_steps']) is type(parent['adam_steps']) is int
            and 0 < parent['initial_steps'] <= parent['adam_steps'] - 2*ROUNDS,
            'Unexpected E900 endpoint')


def decode(raw, pin):
    require(_hash(pin) and digest(raw) == pin, 'Unverified forecast parents')
    doc = json.loads(raw)
    require(type(doc) is dict and raw == canonical(doc)
            and set(doc) == {'version', 'updates', 'plan', 'launch', 'report', 'parents'}
            and type(doc['version']) is int and doc['version'] == 1 and doc['updates'] == ROUNDS
            and all(_hash(doc[k]) for k in ('plan', 'launch', 'report'))
            and type(doc['parents']) is dict and doc['parents'].keys() == STREAMS.keys(),
            'Wrong forecast manifest')
    parents = doc['parents']
    for job, p in parents.items():
        _check(p, job)
    require(len({p[k] for p in parents.values() for k in ('checkpoint', 'initial')}) == 4
            and all(len({p[k] for p in parents.values()}) == 2 for k in ('origin', 'archive')),
            'Repeated forecast origin')
    return parents


def admit(parent, job, payload):
    _check(parent, job)
    require(0 < len(payload) <= 64 << 20 and digest(payload) == parent['checkpoint'],
            'Wrong forecast checkpoint')
    return parent


def _source(job, lane):
    if job in STREAMS:
        return f'.neural/{job}/scratch.pt'
    # The two current arms share an initial checkpoint. During a first
    # restore the path in the parent is its original E900 lane's source.
    key, = (key for key, spec in STREAMS.items() if spec[0] == job)
    return prior._source(job, LANES[STREAMS[key][1]])


_restore = FunctionType(prior.restore.__code__, dict(vars(prior), _check=_check, _source=_source))


def restore(model, opt, state, args, record):
    from forecast_registration import SEEDS
    job, lane = args.output.parent.name, args.output.name
    require(job in STREAMS and lane in LANES and args.seed == SEEDS[job][LANES.index(lane)]
            and record['rate'] == BASE, 'Wrong forecast restore')
    _restore(model, opt, state, args, record)


def _extract(path, job, parent):
    name, slot = STREAMS[job][:2]
    target = f'.neural/{name}/lane{slot}/{ROUNDS-1:04d}.pt'
    require(path.resolve(strict=True) == path.absolute() and path.is_file(), 'Invalid E900 archive')
    data = None
    with path.open('rb') as source:
        require(file_digest(source, 'sha256').hexdigest() == parent['archive'], 'Changed E900 archive')
        source.seek(0)
        with tarfile.open(fileobj=source, mode='r|gz') as archive:
            for m in archive:
                if m.name == target:
                    require(data is None and m.isfile() and 0 < m.size <= 64 << 20, 'Invalid E900 member')
                    data = archive.extractfile(m).read()
    require(data is not None, 'Missing E900 endpoint')
    admit(parent, job, data)
    return data


def seal(attempt):
    import heads_replicates as heads
    import stride_results as results
    attempt = Path(attempt)
    study, root = results.protocol(), results.plan.TARGET
    require(attempt.resolve(strict=True) == attempt.absolute()
            and attempt.parent.resolve() == root.resolve(strict=True), 'Wrong E900 attempt')
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=study)
    report = results.report(attempt)
    signed, course, pins = results.plan._sealed(root)
    require((signed['plan'], signed['launch'], study.rounds) == (study.manifest, study.launch, ROUNDS)
            and pins['native.py'] == WORKER and report['games'] == 4*ROUNDS*432, 'Wrong E900 package')
    parents = {}
    for i, (job, device) in enumerate(zip(STREAMS, report['devices'], strict=True)):
        base = lineage(course, job)
        name, lane = base['job'], LANES[base['lane']]
        stats = device['training'][lane]
        require(device['slot'] == i and device['job'] == name and device['archive'] == receipts[name]
                and set(device['training']) == set(device['endpoints']) == set(LANES)
                and device['games'] == 2*ROUNDS*432 and stats['seed'] == base['seed']
                and stats['parent'] == base['initial'] and stats['rate'] == BASE
                and stats['updates'] == ROUNDS and stats['games'] == ROUNDS*432 and stats['epochs'] == 2,
                'Changed forecast parent')
        parents[job] = dict(base, adam_steps=stats['steps'], archive=device['archive'],
                            checkpoint=device['endpoints'][lane])
    raw = canonical(dict(version=1, updates=ROUNDS, plan=study.manifest, launch=study.launch,
                         report=digest(canonical(report)), parents=parents))
    decode(raw, digest(raw))
    return raw, {job: _extract(attempt/(p['job']+'.tar.gz'), job, p) for job, p in parents.items()}
